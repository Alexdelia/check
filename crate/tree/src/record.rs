use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::{Entry, EntryKind, ObjectId};

pub(crate) fn entry_of(mode: &[u8], id: &[u8]) -> Option<Entry> {
	Some(Entry {
		id: ObjectId::parse(id)?,
		kind: EntryKind::from_mode(mode)?,
	})
}

pub(crate) fn entry_record(path: &Path, entry: &Entry) -> Vec<u8> {
	format!("{mode} {id} 0\t", id = entry.id, mode = entry.kind.mode())
		.into_bytes()
		.into_iter()
		.chain(path_record(path))
		.collect()
}

pub(crate) fn path_of(byte_list: &[u8]) -> PathBuf {
	PathBuf::from(OsStr::from_bytes(byte_list))
}

pub(crate) fn path_record(path: &Path) -> impl Iterator<Item = u8> + '_ {
	path.as_os_str().as_bytes().iter().copied().chain([0])
}

pub(crate) fn record_list(output: &[u8]) -> impl Iterator<Item = &[u8]> {
	output
		.split(|byte| *byte == 0)
		.filter(|record| !record.is_empty())
}

pub(crate) fn split_once(byte_list: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
	let mut part_list = byte_list.splitn(2, |byte| *byte == separator);
	Some((part_list.next()?, part_list.next()?))
}
