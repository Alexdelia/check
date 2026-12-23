use std::ffi::OsStr;
use std::fs;

use crate::git_folder::{GitFolder, is_git, is_relative_git};
use crate::test_support::ShellSandbox;

#[test]
fn main_worktree_has_1_folder() {
	let sandbox = ShellSandbox::new();
	let plain = GitFolder::plain(sandbox.root().join(".git"));
	assert!(!is_git(sandbox.root()));
	assert_eq!(GitFolder::of(sandbox.root()), plain);
	fs::create_dir_all(&plain.own).unwrap();
	assert!(is_git(sandbox.root()));
	assert_eq!(GitFolder::of(sandbox.root()), plain);
	assert!(!plain.is_linked());
}

#[test]
fn linked_worktree_has_its_own_folder_and_the_common_one() {
	let sandbox = ShellSandbox::new();
	let linked = GitFolder::of(&sandbox.add_linked_root("one"));
	let common = sandbox.root().join(".git");
	assert!(linked.is_linked());
	assert_eq!(linked.own, common.join("worktrees/one"));
	assert_eq!(linked.common, common);
}

#[test]
fn git_file_may_be_relative_or_broken() {
	let sandbox = ShellSandbox::new();
	let entry = sandbox.root().join(".git");
	let bare = sandbox.root().join(".bare");
	fs::create_dir_all(&bare).unwrap();
	fs::write(&entry, "gitdir: ./.bare\n").unwrap();
	assert_eq!(GitFolder::of(sandbox.root()), GitFolder::plain(bare));
	fs::write(&entry, "gitdir: /no/such folder").unwrap();
	assert_eq!(
		GitFolder::of(sandbox.root()),
		GitFolder::plain("/no/such folder".into())
	);
	fs::write(&entry, "nothing").unwrap();
	assert_eq!(GitFolder::of(sandbox.root()), GitFolder::plain(entry));
}

#[test]
fn relative_git_folder_is_recognized() {
	for (value, is_relative) in [
		(".git", true),
		(".git/hooks", true),
		(".gitignore", false),
		("/a/.git", false),
		("", false),
	] {
		assert_eq!(is_relative_git(OsStr::new(value)), is_relative, "{value}");
	}
}
