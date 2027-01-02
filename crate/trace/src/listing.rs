use std::ffi::OsString;
use std::fs::{self, FileType};
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::FileTypeExt as _;
use std::path::Path;

use once::ContentHash;
use serde::{Deserialize, Serialize};

use crate::{JudgedKind, is_tool_state};

const NAME_END: u8 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NameRole {
	Known,
	Never,
	Other,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct NameList {
	pub known: ContentHash,
	pub whole: ContentHash,
}

fn hash(mut entry_list: Vec<(Vec<u8>, u8)>) -> ContentHash {
	entry_list.sort_unstable();
	let byte_list: Vec<u8> = entry_list
		.into_iter()
		.flat_map(|(name, kind)| name.into_iter().chain([NAME_END, kind]))
		.collect();
	ContentHash::of(&byte_list)
}

fn is_special(file_type: FileType) -> bool {
	file_type.is_block_device()
		|| file_type.is_char_device()
		|| file_type.is_fifo()
		|| file_type.is_socket()
}

fn kind(file_type: FileType) -> u8 {
	if file_type.is_dir() {
		b'd'
	} else if file_type.is_symlink() {
		b'l'
	} else if is_special(file_type) {
		b's'
	} else {
		b'f'
	}
}

pub(crate) fn known_hash(entry_iter: impl Iterator<Item = (OsString, JudgedKind)>) -> ContentHash {
	hash(
		entry_iter
			.map(|(name, known)| {
				let kind = match known {
					JudgedKind::File => b'f',
					JudgedKind::Folder => b'd',
					JudgedKind::Link => b'l',
				};
				(name.into_vec(), kind)
			})
			.collect(),
	)
}

pub(crate) fn listing<Judged>(folder: &Path, role: Judged) -> io::Result<NameList>
where
	Judged: Fn(&Path) -> NameRole,
{
	let mut known_list = Vec::new();
	let mut whole_list = Vec::new();
	for found in fs::read_dir(folder)? {
		let entry = found?;
		let name = entry.file_name();
		let name_role = role(Path::new(&name));
		if name_role == NameRole::Never {
			continue;
		}
		let named = (name.into_vec(), kind(entry.file_type()?));
		if name_role == NameRole::Known {
			known_list.push(named.clone());
		}
		whole_list.push(named);
	}
	Ok(NameList {
		known: hash(known_list),
		whole: hash(whole_list),
	})
}

pub fn listing_hash(folder: &Path) -> io::Result<ContentHash> {
	listing(folder, |name| {
		if is_tool_state(name.as_os_str()) {
			NameRole::Never
		} else {
			NameRole::Other
		}
	})
	.map(|name_list| name_list.whole)
}
