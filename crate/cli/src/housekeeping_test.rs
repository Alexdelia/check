use std::fs;

use crate::housekeeping::common_folder;

#[test]
fn a_plain_checkout_keeps_everything_in_its_git_folder() {
	let folder = tempfile::tempdir().expect("no temporary folder");
	fs::create_dir_all(folder.path().join(".git")).expect("no folder");
	assert_eq!(common_folder(folder.path()), folder.path().join(".git"));
}

#[test]
fn a_linked_worktree_shares_the_folder_of_the_repository() {
	let folder = tempfile::tempdir().expect("no temporary folder");
	let linked = folder.path().join("main/.git/worktrees/other");
	let worktree = folder.path().join("other");
	fs::create_dir_all(&linked).expect("no folder");
	fs::create_dir_all(&worktree).expect("no folder");
	fs::write(linked.join("commondir"), "../..\n").expect("no file");
	fs::write(
		worktree.join(".git"),
		format!("gitdir: {linked}\n", linked = linked.display()),
	)
	.expect("no file");
	assert_eq!(
		fs::canonicalize(common_folder(&worktree)).expect("no such folder"),
		fs::canonicalize(folder.path().join("main/.git")).expect("no such folder")
	);
}

#[test]
fn no_repository_is_its_own_folder() {
	let folder = tempfile::tempdir().expect("no temporary folder");
	assert_eq!(common_folder(folder.path()), folder.path());
}
