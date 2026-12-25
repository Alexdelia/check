use std::ffi::OsStr;
use std::fs::{self, DirBuilder, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use environment::Place;
use lockfile::LockFile;
use tempfile::{Builder, tempfile};

use crate::folder_removal::remove_folder;

const CREATION_LOCK_NAME: &str = "creation.lock";
const LOCK_NAME: &str = "lock";
const PRIVATE_MODE: u32 = 0o700;
const SHARED_MODE_BIT_LIST: u32 = 0o077;
const UNLOCKED_LIMIT: Duration = Duration::from_hours(24);

#[derive(Debug)]
pub(crate) struct PrivateFolder {
	_lock: LockFile,
	directory: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CheckFolder {
	pub home: PathBuf,
	pub link: PathBuf,
	pub scratch: PathBuf,
	pub temporary: PathBuf,
}

impl CheckFolder {
	pub(crate) fn create(
		run_folder: &Path,
		number: usize,
		link_list: &[PathBuf],
	) -> io::Result<Self> {
		let top = run_folder.join(number.to_string());
		let folder = Self {
			home: top.join("home"),
			link: top.join("link"),
			scratch: top.join("scratch"),
			temporary: top.join("tmp"),
		};
		for path in [
			&folder.home,
			&folder.link,
			&folder.scratch,
			&folder.temporary,
		] {
			fs::create_dir_all(path)?;
		}
		for program in link_list {
			if let Some(name) = program.file_name() {
				symlink(program, folder.link.join(name))?;
			}
		}
		Ok(folder)
	}

	pub(crate) fn place<'folder>(&'folder self, root: &'folder Path) -> Place<'folder> {
		Place {
			home: &self.home,
			link: &self.link,
			root,
			temporary: &self.temporary,
		}
	}
}

impl PrivateFolder {
	pub(crate) fn create(parent: &Path) -> io::Result<Self> {
		DirBuilder::new()
			.recursive(true)
			.mode(PRIVATE_MODE)
			.create(parent)?;
		let own = tempfile()?.metadata()?;
		ensure_private(parent, &own)?;
		let _creation = LockFile::exclusive(&parent.join(CREATION_LOCK_NAME))?;
		sweep(parent, &own);
		let directory = Builder::new().prefix("").tempdir_in(parent)?;
		let lock = LockFile::exclusive(&directory.path().join(LOCK_NAME))?;
		Ok(Self {
			_lock: lock,
			directory: directory.keep(),
		})
	}

	pub(crate) fn path(&self) -> &Path {
		&self.directory
	}
}

impl Drop for PrivateFolder {
	fn drop(&mut self) {
		let _: Option<()> = removed(&self.directory).ok();
	}
}

fn ensure_private(parent: &Path, own: &Metadata) -> io::Result<()> {
	let metadata = fs::symlink_metadata(parent)?;
	let is_private = metadata.is_dir()
		&& metadata.uid() == own.uid()
		&& metadata.mode() & SHARED_MODE_BIT_LIST == 0;
	if is_private {
		return Ok(());
	}
	Err(io::Error::new(
		ErrorKind::PermissionDenied,
		format!(
			"{parent} is not a folder that only this user can open, remove it or set TMPDIR",
			parent = parent.display()
		),
	))
}

fn is_abandoned(folder: &Path, own: &Metadata) -> io::Result<bool> {
	let metadata = fs::symlink_metadata(folder)?;
	if !metadata.is_dir() {
		return Ok(false);
	}
	let lock = folder.join(LOCK_NAME);
	if lock.try_exists()? {
		return LockFile::is_held(&lock).map(|is_held| !is_held);
	}
	let age = own.modified()?.duration_since(metadata.modified()?);
	Ok(age.is_ok_and(|known| known > UNLOCKED_LIMIT))
}

fn removed(folder: &Path) -> io::Result<()> {
	for entry in fs::read_dir(folder)? {
		let found = entry?;
		if found.file_name() == OsStr::new(LOCK_NAME) {
			continue;
		}
		if found.file_type()?.is_dir() {
			remove_folder(&found.path())?;
		} else {
			fs::remove_file(found.path())?;
		}
	}
	fs::remove_dir_all(folder)
}

fn sweep(parent: &Path, own: &Metadata) {
	for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
		let folder = entry.path();
		if matches!(is_abandoned(&folder, own), Ok(true)) {
			let _: Option<()> = removed(&folder).ok();
		}
	}
}
