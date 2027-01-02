use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use super::Repository;
use crate::copy_folder::copy_folder;
use crate::{ObjectId, Snapshot, Tree, plain_tree};

#[derive(Debug)]
pub(crate) struct SnapshotDirectory {
	path: PathBuf,
}

impl SnapshotDirectory {
	pub(crate) fn answer(&self, repository: &Repository, argument_list: &[&str]) -> String {
		repository.answer_in(&copy_folder(&self.path), argument_list)
	}

	pub(crate) fn assert_holds(&self, repository: &Repository, commit: &ObjectId) {
		let _snapshot = self.open(repository, commit);
		let expected = repository.git().commit_tree(commit).unwrap();
		assert_eq!(self.tree(), expected);
	}

	pub(crate) fn file(&self, path: &str) -> PathBuf {
		copy_folder(&self.path).join(path)
	}

	pub(crate) fn new(repository: &Repository) -> Self {
		Self {
			path: repository.outside("snapshot"),
		}
	}

	pub(crate) fn open(&self, repository: &Repository, commit: &ObjectId) -> Snapshot {
		let git = repository.git();
		let tree = git.tree_id(commit).unwrap();
		Snapshot::open(&git, &tree, &self.path).unwrap()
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
		plain_tree(&copy_folder(&self.path)).unwrap()
	}
}
