use std::path::{Component, Path, PathBuf, absolute};
use std::{fs, io};

use lockfile::LockFile;

use crate::snapshot_store::SnapshotStore;
use crate::{Git, GitError, ObjectId};

const FILLING_MARK: &[u8] = b"filling";

#[derive(Debug)]
pub struct Snapshot {
	_lock: LockFile,
	root: PathBuf,
}

impl Snapshot {
	pub fn open(git: &Git<'_>, tree: &ObjectId, directory: &Path) -> Result<Self, GitError> {
		let expected = git.commit_tree(tree)?;
		let place = GitError::at(directory, |path| absolute(path))?;
		let root = place.join("tree");
		GitError::at(&root, |path| fs::create_dir_all(path))?;
		let lock_path = place.join("lock");
		let lock = GitError::at(&lock_path, LockFile::exclusive)?;
		let was_interrupted = !GitError::at(&lock_path, |path| fs::read(path))?.is_empty();
		GitError::at(&lock_path, |_| lock.rewrite(FILLING_MARK))?;
		let store = SnapshotStore::new(git, root.clone(), place.join("index"));
		store.hold(tree, &expected, was_interrupted)?;
		GitError::at(&lock_path, |_| lock.rewrite(&[]))?;
		Ok(Self { _lock: lock, root })
	}

	pub fn place(&self, path: &Path, content: &[u8]) -> io::Result<()> {
		if !path
			.components()
			.all(|component| matches!(component, Component::Normal(_)))
		{
			return Err(io::Error::from(io::ErrorKind::InvalidInput));
		}
		let target = self.root.join(path);
		if let Some(parent) = target.parent() {
			fs::create_dir_all(parent)?;
		}
		fs::write(target, content)
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}
}
