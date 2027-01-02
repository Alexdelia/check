use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use environment::Place;
use lockfile::LockFile;
use tempfile::Builder;

use crate::folder_removal::remove_folder;
use crate::leased_folder::{LEASE_NAME, LeasedFolder};
use crate::private_parent::private_parent;

pub(crate) const CREATION_LOCK_NAME: &str = "creation.lock";
const LOCK_NAME: &str = "lock";
const LEASE_LIMIT: Duration = Duration::from_hours(24 * 30);
const UNLOCKED_LIMIT: Duration = Duration::from_hours(24);

#[derive(Debug)]
pub(crate) struct PrivateFolder {
	_lock: LockFile,
	directory: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct CheckFolder {
	pub home: PathBuf,
	pub import: PathBuf,
	pub lease: Arc<LeasedFolder>,
	pub link: PathBuf,
	pub scratch: PathBuf,
}

impl CheckFolder {
	pub(crate) fn create(
		run_folder: &Path,
		number: usize,
		link_list: &[PathBuf],
		lease: Arc<LeasedFolder>,
	) -> io::Result<Self> {
		let top = run_folder.join(number.to_string());
		let folder = Self {
			home: top.join("home"),
			import: top.join("import"),
			lease,
			link: top.join("link"),
			scratch: top.join("scratch"),
		};
		for path in [&folder.home, &folder.link, &folder.scratch] {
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
			temporary: self.lease.temporary(),
		}
	}
}

impl PrivateFolder {
	pub(crate) fn create(parent: &Path) -> io::Result<Self> {
		let own = private_parent(parent)?;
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

fn is_abandoned(folder: &Path, own: &Metadata) -> io::Result<bool> {
	let metadata = fs::symlink_metadata(folder)?;
	if !metadata.is_dir() {
		return Ok(false);
	}
	let lock = folder.join(LOCK_NAME);
	if lock.try_exists()? {
		return LockFile::is_held(&lock).map(|is_held| !is_held);
	}
	let is_older = |known: &Metadata, limit: Duration| -> io::Result<bool> {
		let age = own.modified()?.duration_since(known.modified()?);
		Ok(age.is_ok_and(|found| found > limit))
	};
	let lease = folder.join(LEASE_NAME);
	if lease.try_exists()? {
		return Ok(is_older(&fs::metadata(&lease)?, LEASE_LIMIT)? && !LockFile::is_held(&lease)?);
	}
	is_older(&metadata, UNLOCKED_LIMIT)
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

pub(crate) fn sweep(parent: &Path, own: &Metadata) {
	for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
		let folder = entry.path();
		if matches!(is_abandoned(&folder, own), Ok(true)) {
			let _: Option<()> = removed(&folder).ok();
		}
	}
}
