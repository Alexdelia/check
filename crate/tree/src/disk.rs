use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::EntryKind;

const OWNER_EXECUTE_BIT: u32 = 0o100;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum OnDisk {
	Absent,
	Content(Vec<u8>, EntryKind),
	Directory,
}

impl OnDisk {
	pub(crate) fn into_content(self) -> Option<Vec<u8>> {
		match self {
			Self::Content(byte_list, _) => Some(byte_list),
			Self::Absent | Self::Directory => None,
		}
	}
}

fn content(path: &Path, metadata: &Metadata) -> io::Result<OnDisk> {
	if metadata.is_dir() {
		Ok(OnDisk::Directory)
	} else if metadata.is_symlink() {
		fs::read_link(path)
			.map(|target| OnDisk::Content(target.into_os_string().into_vec(), EntryKind::Symlink))
	} else if metadata.is_file() {
		fs::read(path).map(|byte_list| OnDisk::Content(byte_list, file_kind(metadata)))
	} else {
		Ok(OnDisk::Absent)
	}
}

fn file_kind(metadata: &Metadata) -> EntryKind {
	if metadata.permissions().mode() & OWNER_EXECUTE_BIT == 0 {
		EntryKind::File
	} else {
		EntryKind::Executable
	}
}

pub(crate) fn is_behind_symlink(root: &Path, path: &Path) -> bool {
	path.ancestors()
		.skip(1)
		.any(|parent| parent != Path::new("") && root.join(parent).is_symlink())
}

pub(crate) fn kind_of(metadata: &Metadata) -> Option<EntryKind> {
	if metadata.is_symlink() {
		Some(EntryKind::Symlink)
	} else {
		metadata.is_file().then(|| file_kind(metadata))
	}
}

pub(crate) fn read(root: &Path, path: &Path) -> io::Result<OnDisk> {
	if is_behind_symlink(root, path) {
		return Ok(OnDisk::Absent);
	}
	let absolute = root.join(path);
	match fs::symlink_metadata(&absolute).and_then(|metadata| content(&absolute, &metadata)) {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(OnDisk::Absent)
		}
		other => other,
	}
}
