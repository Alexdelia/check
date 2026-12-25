use std::fs::create_dir_all;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use cli_core::lockfile::LockFile;
use environment::Place;
use tempfile::{Builder, TempDir};

const CREATION_LOCK_NAME: &str = "creation.lock";
const LOCK_NAME: &str = "lock";

#[derive(Debug)]
pub(crate) struct AuditFolder {
	_lock: LockFile,
	directory: TempDir,
	home: PathBuf,
	link: PathBuf,
	scratch: PathBuf,
	target: PathBuf,
	temporary: PathBuf,
	trace: PathBuf,
}

impl AuditFolder {
	pub(crate) fn create(parent: &Path, program_list: &[PathBuf]) -> io::Result<Self> {
		create_dir_all(parent)?;
		let _creation = LockFile::exclusive(&parent.join(CREATION_LOCK_NAME))?;
		let directory = Builder::new().prefix("audit-").tempdir_in(parent)?;
		let top = directory.path().to_path_buf();
		let folder = Self {
			_lock: LockFile::exclusive(&top.join(LOCK_NAME))?,
			directory,
			home: top.join("home"),
			link: top.join("link"),
			scratch: top.join("scratch"),
			target: top.join("target"),
			temporary: top.join("tmp"),
			trace: top.join("trace"),
		};
		for path in [
			&folder.home,
			&folder.link,
			&folder.scratch,
			&folder.target,
			&folder.temporary,
			&folder.trace,
		] {
			create_dir_all(path)?;
		}
		for program in program_list {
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

	pub(crate) fn root(&self) -> &Path {
		self.directory.path()
	}

	pub(crate) fn scratch(&self) -> &Path {
		&self.scratch
	}

	pub(crate) fn target(&self) -> &Path {
		&self.target
	}

	pub(crate) fn trace(&self) -> &Path {
		&self.trace
	}
}
