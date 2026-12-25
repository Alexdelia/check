use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt as _, symlink};
use std::path::{Path, PathBuf};

use environment::Place;
use lockfile::LockFile;
use tempfile::{Builder, TempDir};

const CREATION_LOCK_NAME: &str = "creation.lock";
const LOCK_NAME: &str = "lock";
const PRIVATE_MODE: u32 = 0o700;

#[derive(Debug)]
pub(crate) struct PrivateFolder {
	_lock: LockFile,
	directory: TempDir,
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
		let _creation = LockFile::exclusive(&parent.join(CREATION_LOCK_NAME))?;
		sweep(parent);
		let directory = Builder::new().prefix("").tempdir_in(parent)?;
		let lock = LockFile::exclusive(&directory.path().join(LOCK_NAME))?;
		Ok(Self {
			_lock: lock,
			directory,
		})
	}

	pub(crate) fn path(&self) -> &Path {
		self.directory.path()
	}
}

fn sweep(parent: &Path) {
	for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
		let folder = entry.path();
		if matches!(is_abandoned(&folder), Ok(true)) {
			let _: Option<()> = fs::remove_dir_all(&folder).ok();
		}
	}
}

fn is_abandoned(folder: &Path) -> io::Result<bool> {
	let lock = folder.join(LOCK_NAME);
	Ok(lock.try_exists()? && !LockFile::is_held(&lock)?)
}
