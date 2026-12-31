use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::shell_project::lies_above;

const STORED: &str = "0123456789abcdefghijklmnopqrstuv-flake.nix";

struct Tree(TempDir);

impl Tree {
	fn is_own(&self, directory: &str, root: &str) -> bool {
		lies_above(&self.path(STORED), &self.path(directory), &self.path(root))
	}

	fn new() -> Self {
		let tree = Self(TempDir::new().unwrap());
		fs::create_dir_all(tree.path("project/vendor/clone/src")).unwrap();
		fs::write(tree.path(STORED), "{ one }").unwrap();
		fs::write(tree.path("project/flake.nix"), "{ one }").unwrap();
		tree
	}

	fn path(&self, name: &str) -> PathBuf {
		self.0.path().join(name)
	}
}

#[test]
fn file_of_the_folder_or_above_up_to_the_root_counts() {
	let tree = Tree::new();
	assert!(tree.is_own("project", "project"));
	assert!(tree.is_own("project/vendor", "project"));
}

#[test]
fn file_of_a_repository_around_does_not_count() {
	let tree = Tree::new();
	assert!(!tree.is_own("project/vendor/clone/src", "project/vendor/clone"));
}

#[test]
fn file_with_another_content_does_not_count() {
	let tree = Tree::new();
	fs::write(tree.path("project/flake.nix"), "{ two }").unwrap();
	assert!(!tree.is_own("project", "project"));
	fs::remove_file(tree.path(STORED)).unwrap();
	assert!(!tree.is_own("project", "project"));
}
