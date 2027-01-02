use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use super::Repository;
use crate::{ObjectId, Snapshot, Tree, plain_tree};

#[derive(Debug)]
pub(crate) struct SnapshotDirectory {
	path: PathBuf,
}

impl SnapshotDirectory {
	pub(crate) fn answer(&self, repository: &Repository, argument_list: &[&str]) -> String {
		repository.answer_in(&self.path.join("tree"), argument_list)
	}

	pub(crate) fn assert_holds(&self, repository: &Repository, commit: &ObjectId) {
		let _snapshot = self.open(repository, commit);
		let expected = repository.git().commit_tree(commit).unwrap();
		assert_eq!(self.tree(), expected);
	}

	pub(crate) fn file(&self, path: &str) -> PathBuf {
		self.path.join("tree").join(path)
	}

	pub(crate) fn named(repository: &Repository, name: &str) -> Self {
		Self {
			path: repository.outside(name),
		}
	}

	pub(crate) fn new(repository: &Repository) -> Self {
		Self::named(repository, "snapshot")
	}

	pub(crate) fn open(&self, repository: &Repository, commit: &ObjectId) -> Snapshot {
		let git = repository.git();
		let tree = git.tree_id(commit).unwrap();
		Snapshot::open(&git, &tree, Some(commit), &self.path).unwrap()
	}

	pub(crate) fn open_staged(&self, repository: &Repository) -> Snapshot {
		let git = repository.git();
		let tree = git.write_index(None).unwrap();
		Snapshot::open(&git, &tree, None, &self.path).unwrap()
	}

	pub(crate) fn path(&self) -> &Path {
		&self.path
	}

	pub(crate) fn run(&self, repository: &Repository, argument_list: &[&str]) {
		drop(self.answer(repository, argument_list));
	}

	pub(crate) fn stamp(&self, path: &str) -> (i64, i64, u64) {
		let metadata = fs::symlink_metadata(self.file(path)).unwrap();
		(metadata.mtime(), metadata.mtime_nsec(), metadata.ino())
	}

	pub(crate) fn tree(&self) -> Tree {
		plain_tree(&self.path.join("tree")).unwrap()
	}
}
