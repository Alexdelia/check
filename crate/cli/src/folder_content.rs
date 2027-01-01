use std::fs::{self, DirEntry};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::SystemTime;

use engine::remove_folder;

const BLOCK_SIZE: u64 = 512;

pub(crate) fn byte_count(path: &Path) -> u64 {
	let Ok(metadata) = fs::symlink_metadata(path) else {
		return 0;
	};
	if metadata.is_dir() {
		entry_list(path)
			.iter()
			.map(|entry| byte_count(&entry.path()))
			.fold(0, u64::saturating_add)
	} else {
		metadata.blocks().saturating_mul(BLOCK_SIZE)
	}
}

pub(crate) fn entry_list(folder: &Path) -> Vec<DirEntry> {
	fs::read_dir(folder)
		.into_iter()
		.flatten()
		.flatten()
		.collect()
}

pub(crate) fn newest_change(path: &Path) -> Option<SystemTime> {
	let own = fs::symlink_metadata(path).ok()?.modified().ok();
	entry_list(path)
		.iter()
		.filter_map(|entry| entry.metadata().ok()?.modified().ok())
		.chain(own)
		.max()
}

pub(crate) fn removed(path: &Path) -> io::Result<u64> {
	let freed = byte_count(path);
	let is_folder = match fs::symlink_metadata(path) {
		Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
		metadata => metadata?.is_dir(),
	};
	if !is_folder {
		return fs::remove_file(path).map(|()| freed);
	}
	remove_folder(path)?;
	Ok(freed)
}
