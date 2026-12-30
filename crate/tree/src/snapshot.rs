use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf, absolute};

use lockfile::LockFile;

use crate::snapshot_filling::{Filling, kept_index};
use crate::snapshot_store::SnapshotStore;
use crate::{Git, GitError, ObjectId, Tree, WorktreeListing, placement, worktree};

#[derive(Debug)]
pub struct Snapshot {
	_lock: LockFile,
	directory: PathBuf,
	root: PathBuf,
	tracked: Tree,
	tree: ObjectId,
}

impl Snapshot {
	pub fn fill(&self, git: &Git<'_>) -> Result<(), GitError> {
		let filling = GitError::at(&self.directory, |path| Filling::start(path, &self.root))?;
		SnapshotStore::new(git, self.root.clone(), filling.index())
			.hold(&self.tree, &self.tracked)?;
		GitError::at(&self.directory, |_| filling.keep())
	}

	pub fn listing(&self, git: &Git<'_>) -> Result<WorktreeListing, GitError> {
		worktree::listed_tree(
			&git.with_root(self.root.clone()),
			Some(&kept_index(&self.directory)),
		)
	}

	pub fn open(git: &Git<'_>, tree: &ObjectId, directory: &Path) -> Result<Self, GitError> {
		let tracked = git.commit_tree(tree)?;
		let place = GitError::at(directory, |path| absolute(path))?;
		let root = place.join("tree");
		GitError::at(&root, |path| fs::create_dir_all(path))?;
		let snapshot = Self {
			_lock: GitError::at(&place.join("lock"), LockFile::exclusive)?,
			directory: place,
			root,
			tracked,
			tree: *tree,
		};
		snapshot.fill(git)?;
		Ok(snapshot)
	}

	pub fn place(&self, path: &Path, content: &[u8]) -> io::Result<()> {
		placement::place(&self.root, &self.tracked, path, content)
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}

	pub fn unmoved_set(
		&self,
		git: &Git<'_>,
		path_list: &[PathBuf],
	) -> Result<BTreeSet<PathBuf>, GitError> {
		git.with_root(self.root.clone())
			.unmoved_set(&self.tracked, path_list)
	}
}
