use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub(super) type FileStateMap = BTreeMap<String, FileState>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct FileState {
	inode: u64,
	modified: (i64, i64),
	size: u64,
}

pub(super) fn file_state_map(base: &Path, file_list: &[PathBuf]) -> io::Result<FileStateMap> {
	file_list
		.iter()
		.map(|path| {
			let metadata = fs::symlink_metadata(path)?;
			let name = path.strip_prefix(base).unwrap_or(path);
			Ok((
				text_of(name),
				FileState {
					inode: metadata.ino(),
					modified: (metadata.mtime(), metadata.mtime_nsec()),
					size: metadata.size(),
				},
			))
		})
		.collect()
}

fn text_of(path: &Path) -> String {
	path.as_os_str()
		.as_bytes()
		.iter()
		.copied()
		.map(char::from)
		.collect()
}
