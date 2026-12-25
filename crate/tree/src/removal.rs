use std::fs::{self, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

const OWNER_ACCESS: u32 = 0o700;

pub(crate) fn emptied(folder: &Path) -> io::Result<()> {
	let is_folder = fs::symlink_metadata(folder).is_ok_and(|metadata| metadata.is_dir());
	if is_folder && fs::read_dir(folder)?.next().is_none() {
		return Ok(());
	}
	removed(folder)?;
	fs::create_dir_all(folder)
}

pub(crate) fn removed(path: &Path) -> io::Result<()> {
	let outcome = fs::symlink_metadata(path).and_then(|metadata| {
		if metadata.is_dir() {
			fs::remove_dir_all(path)
		} else {
			fs::remove_file(path)
		}
	});
	match outcome {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(())
		}
		other => other,
	}
}

pub(crate) fn unlocked(folder: &Path) -> io::Result<()> {
	unlocked_alone(folder)?;
	for entry in fs::read_dir(folder)? {
		let found = entry?;
		if found.file_type()?.is_dir() {
			unlocked(&found.path())?;
		}
	}
	Ok(())
}

pub(crate) fn unlocked_alone(folder: &Path) -> io::Result<()> {
	let mode = fs::symlink_metadata(folder)?.permissions().mode();
	fs::set_permissions(folder, Permissions::from_mode(mode | OWNER_ACCESS))
}
