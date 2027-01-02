use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use crate::test_support::{Repository, SnapshotDirectory, program_on_path};
use crate::{Git, Snapshot};

#[test]
fn configuration_of_the_worktree_changes_nothing() {
	let repository = Repository::new();
	repository.write("folder/file", "1");
	repository.write("other/file", "1");
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	repository.run(&["sparse-checkout", "set", "--cone", "folder"]);
	assert!(!repository.path("other/file").exists());
	for (key, value) in [
		("core.fsmonitor", "/nowhere/monitor"),
		("core.splitIndex", "true"),
		("core.untrackedCache", "true"),
		("core.sparseCheckout", "true"),
		("submodule.recurse", "true"),
		("clean.requireForce", "true"),
	] {
		repository.run(&["config", key, value]);
	}
	let directory = SnapshotDirectory::new(&repository);
	directory.assert_holds(&repository, &commit);
	directory.assert_holds(&repository, &commit);
	let shared_index = fs::read_dir(repository.path(".git"))
		.unwrap()
		.filter(|entry| {
			let name = entry.as_ref().unwrap().file_name();
			name.to_string_lossy().starts_with("sharedindex")
		})
		.count();
	assert_eq!(shared_index, 0);
}

#[test]
fn what_a_tool_did_is_undone_even_when_git_was_told_to_overlook_it() {
	let repository = Repository::new();
	repository.write("readme", "1");
	repository.write("run", "1");
	let commit = repository.commit_id("one");
	for (key, value) in [
		("core.fileMode", "false"),
		("core.ignoreCase", "true"),
		("core.ignoreStat", "true"),
	] {
		repository.run(&["config", key, value]);
	}
	let directory = SnapshotDirectory::new(&repository);
	directory.assert_holds(&repository, &commit);
	fs::write(directory.file("README"), "1").unwrap();
	fs::write(directory.file("readme"), "2").unwrap();
	fs::set_permissions(directory.file("run"), Permissions::from_mode(0o755)).unwrap();
	assert_eq!(
		directory.answer(&repository, &["status", "--porcelain"]),
		"M readme\n M run\n?? README"
	);
	directory.assert_holds(&repository, &commit);
}

#[test]
fn hooks_of_the_repository_never_run() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let trace = repository.outside("trace");
	repository.write(
		".git/hooks/post-index-change",
		&format!(
			"#!{bash}\necho ran >'{trace}'\n",
			bash = program_on_path("bash").display(),
			trace = trace.display()
		),
	);
	repository.set_mode(".git/hooks/post-index-change", 0o755);
	drop(SnapshotDirectory::new(&repository).open(&repository, &commit));
	let git = repository.git();
	assert!(!git.write_index(None).unwrap().is_zero());
	drop(git.worktree_tree().unwrap());
	assert!(!trace.exists());
	repository.run(&["read-tree", "HEAD"]);
	assert!(trace.exists());
}

#[test]
fn bare_repository_and_linked_worktree_share_a_snapshot() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let bare = repository.outside("bare");
	repository.run(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);
	let linked = repository.outside("linked");
	repository.run_in(
		&bare,
		&[
			"worktree",
			"add",
			"--quiet",
			linked.to_str().unwrap(),
			"main",
		],
	);
	let directory = SnapshotDirectory::new(&repository);
	for start in [&bare, &linked] {
		let git = Git::discover(repository.capture(), start).unwrap().unwrap();
		let tree = git.tree_id(&commit).unwrap();
		drop(Snapshot::open(&git, &tree, Some(&commit), directory.path()).unwrap());
		assert_eq!(directory.tree(), git.commit_tree(&commit).unwrap());
	}
}
