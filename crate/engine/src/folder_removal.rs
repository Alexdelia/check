use std::fs::{self, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

const OWNER_ONLY: u32 = 0o700;

pub fn remove_folder(folder: &Path) -> io::Result<()> {
	match fs::remove_dir_all(folder) {
		Err(error) if error.kind() == ErrorKind::PermissionDenied => {
			open(folder)?;
			fs::remove_dir_all(folder)
		}
		outcome => outcome,
	}
}

fn open(folder: &Path) -> io::Result<()> {
	fs::set_permissions(folder, Permissions::from_mode(OWNER_ONLY))?;
	for entry in fs::read_dir(folder)?.flatten() {
		if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
			open(&entry.path())?;
		}
	}
	Ok(())
}
