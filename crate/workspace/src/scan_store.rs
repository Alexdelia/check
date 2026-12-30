use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use setting::{ScanMemory, ScanQuestion, SourceQuestion};
use tree::{EntryKind, ObjectId};

use crate::View;
use crate::answer_map::AnswerMap;

const CONTENT_DOMAIN: &str = "scan-content";
const EACH_DOMAIN: &str = "scan-each";
const KEY_DOMAIN: &str = "scan";
const KEY_VERSION: u32 = 1;

#[derive(Debug)]
pub(crate) struct ScanStore<'store> {
	pub folder: Option<&'store Path>,
	pub view: View<'store>,
}

impl ScanStore<'_> {
	fn each_path(&self, question: &SourceQuestion<'_>) -> Option<PathBuf> {
		let mut encoder = KeyEncoder::new(EACH_DOMAIN, KEY_VERSION);
		for text in question.rule_text_list {
			encoder.push_text(text);
		}
		Some(self.folder?.join(encoder.key().to_string()))
	}

	fn entry_id(&self, path: &Path) -> Option<ObjectId> {
		let entry = self.view.listing.tree.get(path)?;
		(entry.kind != EntryKind::Symlink).then_some(entry.id)
	}

	fn key(&self, question: &ScanQuestion<'_>) -> Option<Key> {
		let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
		encoder.push_count(question.rule_text_list.len());
		for text in question.rule_text_list {
			encoder.push_text(text);
		}
		encoder.push_count(usize::from(question.is_exact));
		encoder.push_count(question.candidate_list.len());
		for path in question.candidate_list {
			encoder.push_byte_list(path.as_os_str().as_bytes());
		}
		encoder.push_count(question.source_list.len());
		for path in question.source_list {
			let entry = self.view.listing.tree.get(path)?;
			if entry.kind == EntryKind::Symlink {
				return None;
			}
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_text(&entry.id.to_string());
		}
		Some(encoder.key())
	}

	fn path(&self, question: &ScanQuestion<'_>) -> Option<PathBuf> {
		let folder = self.folder?;
		Some(folder.join(self.key(question)?.to_string()))
	}
}

impl ScanMemory for ScanStore<'_> {
	fn keep(&self, question: &ScanQuestion<'_>, answer: &[u8]) {
		if let Some(path) = self.path(question) {
			let _: Option<()> = written(&path, answer).ok();
		}
	}

	fn keep_each(&self, question: &SourceQuestion<'_>, answer_list: &[Option<Vec<u8>>]) {
		let Some(path) = self.each_path(question) else {
			return;
		};
		let mut answer_map = AnswerMap::default();
		for (source, answer) in question.source_list.iter().zip(answer_list) {
			if let (Some(id), Some(text)) = (self.entry_id(source), answer) {
				answer_map.insert(id, text.clone());
			}
		}
		if let Some(known) = recalled(&path).and_then(|stored| AnswerMap::parse(&stored)) {
			answer_map.add_older(known);
		}
		let _: Option<()> = written(&path, &answer_map.byte_list()).ok();
	}

	fn recall(&self, question: &ScanQuestion<'_>) -> Option<Vec<u8>> {
		recalled(&self.path(question)?)
	}

	fn recall_each(&self, question: &SourceQuestion<'_>) -> Vec<Option<Vec<u8>>> {
		let known = self
			.each_path(question)
			.and_then(|path| AnswerMap::parse(&recalled(&path)?))
			.unwrap_or_default();
		question
			.source_list
			.iter()
			.map(|path| known.get(&self.entry_id(path)?).map(<[u8]>::to_vec))
			.collect()
	}
}

fn content_mark(answer: &[u8]) -> String {
	let mut encoder = KeyEncoder::new(CONTENT_DOMAIN, KEY_VERSION);
	encoder.push_byte_list(answer);
	encoder.key().to_string()
}

fn recalled(path: &Path) -> Option<Vec<u8>> {
	let stored = fs::read(path).ok()?;
	let end = stored.iter().position(|&byte| byte == b'\n')?;
	let (mark, rest) = stored.split_at_checked(end)?;
	let answer = rest.get(1..)?;
	(mark == content_mark(answer).as_bytes()).then(|| answer.to_vec())
}

fn written(path: &Path, answer: &[u8]) -> io::Result<()> {
	if let Some(folder) = path.parent() {
		fs::create_dir_all(folder)?;
	}
	fs::write(
		path,
		[content_mark(answer).as_bytes(), b"\n", answer].concat(),
	)
}
