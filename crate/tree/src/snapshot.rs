use std::fs;
use std::io;
use std::path::{Path, PathBuf, absolute};

use lockfile::LockFile;

use crate::snapshot_filling::Filling;
use crate::snapshot_store::SnapshotStore;
use crate::{Git, GitError, ObjectId, Tree, placement};

#[derive(Debug)]
pub struct Snapshot {
	_lock: LockFile,
	root: PathBuf,
	tracked: Tree,
}

impl Snapshot {
	pub fn open(git: &Git<'_>, tree: &ObjectId, directory: &Path) -> Result<Self, GitError> {
		let tracked = git.commit_tree(tree)?;
		let place = GitError::at(directory, |path| absolute(path))?;
		let root = place.join("tree");
		GitError::at(&root, |path| fs::create_dir_all(path))?;
		let lock = GitError::at(&place.join("lock"), LockFile::exclusive)?;
		let filling = GitError::at(&place, |path| Filling::start(path, &root))?;
		SnapshotStore::new(git, root.clone(), filling.index()).hold(tree, &tracked)?;
		GitError::at(&place, |_| filling.keep())?;
		Ok(Self {
			_lock: lock,
			root,
			tracked,
		})
	}

	pub fn place(&self, path: &Path, content: &[u8]) -> io::Result<()> {
		placement::place(&self.root, &self.tracked, path, content)
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}
}
