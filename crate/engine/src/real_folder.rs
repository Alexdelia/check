use std::fs;
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd as _, OwnedFd};
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, Mode, OFlags, openat};

use crate::folder_removal::remove_folder;

const HELD: OFlags = OFlags::CLOEXEC
	.union(OFlags::DIRECTORY)
	.union(OFlags::NOFOLLOW);

pub(crate) fn empty_real_folder(folder: &Path) -> io::Result<()> {
	let held = openat(CWD, folder, HELD, Mode::empty())?;
	for entry in fs::read_dir(held_path(&held, folder))? {
		let found = entry?;
		if found.file_type()?.is_dir() {
			remove_folder(&found.path())?;
		} else {
			fs::remove_file(found.path())?;
		}
	}
	Ok(())
}

pub(crate) fn ensure_real_folder(folder: &Path) -> io::Result<()> {
	made(folder).map_err(|error| {
		io::Error::new(
			error.kind(),
			format!("{folder}: {error}", folder = folder.display()),
		)
	})
}

fn held_path(held: &OwnedFd, folder: &Path) -> PathBuf {
	let own = PathBuf::from(format!("/proc/self/fd/{number}", number = held.as_raw_fd()));
	if own.is_dir() {
		own
	} else {
		folder.to_path_buf()
	}
}

fn made(folder: &Path) -> io::Result<()> {
	match fs::symlink_metadata(folder) {
		Ok(found) if found.is_dir() => return Ok(()),
		Ok(_) => fs::remove_file(folder)?,
		Err(error) if error.kind() == ErrorKind::NotFound => {}
		Err(error) => return Err(error),
	}
	fs::DirBuilder::new().create(folder)
}
