use std::fs::{self, DirEntry, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::SystemTime;

const OWNER_ONLY: u32 = 0o700;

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
		metadata.len()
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
	match fs::remove_dir_all(path) {
		Err(error) if error.kind() == ErrorKind::PermissionDenied => {
			opened(path)?;
			fs::remove_dir_all(path)?;
		}
		outcome => outcome?,
	}
	Ok(freed)
}

fn opened(folder: &Path) -> io::Result<()> {
	fs::set_permissions(folder, Permissions::from_mode(OWNER_ONLY))?;
	entry_list(folder)
		.iter()
		.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
		.try_for_each(|entry| opened(&entry.path()))
}
