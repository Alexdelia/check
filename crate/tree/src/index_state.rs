use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::git_env::INDEX_FILE;
use crate::index_file::{IndexFile, SPLIT};
use crate::index_reader::ExtensionName;
use crate::index_stamp::IndexTime;
use crate::record::split_once;
use crate::tracked_file::split_stat;
use crate::{Git, ObjectId};

const ABSENT: &[u8] = b"absent";
const ENTRY_ARGUMENT_LIST: [&str; 5] = ["ls-files", "--stage", "-v", "-z", "--debug"];
const FLAG_START: &str = "\tflags: ";
const INTENT_TO_ADD: u32 = 0x2000_0000;
const MEMORY_LIST: [ExtensionName; 2] = [*b"FSMN", *b"UNTR"];
const RADIX: u32 = 16;

fn entry_list(index: &IndexFile) -> Vec<u8> {
	index
		.file_list()
		.iter()
		.flat_map(|file| {
			let mut text = format!(
				"{mode} {id} {flag_set:x}\t",
				flag_set = file.flag_set,
				id = file.entry.id,
				mode = file.entry.kind.mode()
			)
			.into_bytes();
			text.extend_from_slice(index.path(file));
			text.push(0);
			text
		})
		.collect()
}

pub(crate) fn index_state(git: &Git<'_>, path: &Path) -> Option<ObjectId> {
	let key = |text: &[u8]| ObjectId::of_blob(git.format(), text);
	let place = git.root().map_or_else(|| path.to_path_buf(), |root| root.join(path));
	let byte_list = match fs::read(&place) {
		Ok(found) => found,
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			return Some(key(ABSENT));
		}
		Err(_) => return None,
	};
	let index = IndexFile::parse_any(&byte_list, git.format(), IndexTime::default())?;
	if MEMORY_LIST.iter().any(|name| index.has_extension(*name)) {
		return None;
	}
	if index.has_extension(SPLIT) {
		return split_entry_list(git, &place).map(|text| key(&text));
	}
	Some(key(&entry_list(&index)))
}

fn is_intent_to_add(stat: &[u8]) -> Option<bool> {
	let (_, flag_text) = str::from_utf8(stat).ok()?.split_once(FLAG_START)?;
	let flag_set = u32::from_str_radix(flag_text.trim_end(), RADIX).ok()?;
	Some(flag_set & INTENT_TO_ADD != 0)
}

fn split_entry_list(git: &Git<'_>, path: &Path) -> Option<Vec<u8>> {
	let call = git.plain_call(&ENTRY_ARGUMENT_LIST).env(INDEX_FILE, path);
	let captured = git.passed(&call).ok()?;
	let mut remaining = captured.stdout.as_slice();
	let mut text = Vec::new();
	while !remaining.is_empty() {
		let (record, after) = split_once(remaining, 0)?;
		let (stat, next) = split_stat(after)?;
		text.extend_from_slice(record);
		text.extend([0, u8::from(is_intent_to_add(stat)?)]);
		remaining = next;
	}
	Some(text)
}

