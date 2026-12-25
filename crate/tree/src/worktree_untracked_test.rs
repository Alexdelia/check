use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::test_support::Repository;

fn untracked_set(repository: &Repository) -> BTreeSet<PathBuf> {
	let listing = repository.git().worktree_tree().unwrap();
	assert!(
		listing
			.untracked_set
			.iter()
			.all(|path| listing.tree.contains(path))
	);
	listing.untracked_set
}

#[test]
fn untracked_set_names_what_git_does_not_know() {
	let repository = Repository::new();
	repository.write(".gitignore", "ignored\n");
	repository.write("clean", "1");
	repository.write("modified", "1");
	repository.write("unstaged", "1");
	repository.commit("one");
	repository.write("modified", "2");
	repository.write("staged", "1");
	repository.run(&["add", "staged"]);
	repository.write("intended", "1");
	repository.run(&["add", "--intent-to-add", "intended"]);
	repository.run(&["rm", "--quiet", "--cached", "unstaged"]);
	repository.write("ignored", "1");
	repository.write("folder/new", "1");
	repository.write("nested/file", "1");
	repository.run_in(&repository.path("nested"), &["init", "--quiet"]);
	let raw_name = Path::new(OsStr::from_bytes(b"-raw \n\xff"));
	fs::write(repository.root().join(raw_name), "1").unwrap();
	assert_eq!(
		untracked_set(&repository),
		BTreeSet::from([
			PathBuf::from("folder/new"),
			PathBuf::from("unstaged"),
			raw_name.to_path_buf(),
		])
	);
	assert!(repository.worktree_tree().contains(Path::new("intended")));
}

#[test]
fn clean_worktree_has_no_untracked_file() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.commit("one");
	assert_eq!(untracked_set(&repository), BTreeSet::new());
}
