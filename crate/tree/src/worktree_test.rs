use std::fs;

use crate::test_support::{Repository, file, tree_of};
use crate::{Entry, EntryKind};

#[test]
fn clean_modified_deleted_and_untracked_files() {
	let repository = Repository::new();
	for name in ["clean", "modified", "deleted", "staged-again"] {
		repository.write(name, "1");
	}
	repository.write(".gitignore", "ignored\n");
	repository.commit("one");
	repository.write("modified", "2");
	fs::remove_file(repository.path("deleted")).unwrap();
	repository.write("staged-again", "2");
	repository.run(&["add", "staged-again"]);
	repository.write("staged-again", "3");
	repository.write("folder/untracked", "1");
	repository.write("ignored", "1");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[
			(".gitignore", file("ignored\n")),
			("clean", file("1")),
			("folder/untracked", file("1")),
			("modified", file("2")),
			("staged-again", file("3")),
		])
	);
}

#[test]
fn staged_deletion_keeps_a_file_that_is_still_there_unless_ignored() {
	let repository = Repository::new();
	repository.write("gone", "1");
	repository.write("ignored", "1");
	repository.write("kept", "1");
	repository.commit("one");
	repository.run(&["rm", "--quiet", "gone"]);
	repository.run(&["rm", "--quiet", "--cached", "ignored", "kept"]);
	repository.write(".gitignore", "ignored");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[(".gitignore", file("ignored")), ("kept", file("1"))])
	);
}

#[test]
fn staged_only_and_intended_files_are_there() {
	let repository = Repository::new();
	repository.write("staged", "1");
	repository.run(&["add", "staged"]);
	repository.write("intended", "2");
	repository.write("intended-then-gone", "2");
	repository.run(&["add", "--intent-to-add", "intended", "intended-then-gone"]);
	fs::remove_file(repository.path("intended-then-gone")).unwrap();
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("intended", file("2")), ("staged", file("1"))])
	);
}

#[test]
fn mode_change_alone_is_a_change() {
	let repository = Repository::new();
	repository.write("run", "1");
	repository.commit("one");
	repository.set_mode("run", 0o755);
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[(
			"run",
			Entry {
				kind: EntryKind::Executable,
				..file("1")
			}
		)])
	);
}

#[test]
fn files_git_was_told_to_overlook_are_read() {
	let repository = Repository::new();
	for name in ["assumed", "assumed-gone", "skipped", "skipped-gone"] {
		repository.write(name, "1");
	}
	repository.commit("one");
	repository.run(&[
		"update-index",
		"--assume-unchanged",
		"assumed",
		"assumed-gone",
	]);
	repository.run(&["update-index", "--skip-worktree", "skipped", "skipped-gone"]);
	repository.write("assumed", "2");
	repository.write("skipped", "2");
	fs::remove_file(repository.path("assumed-gone")).unwrap();
	fs::remove_file(repository.path("skipped-gone")).unwrap();
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("assumed", file("2")), ("skipped", file("2"))])
	);
}

#[test]
fn unmerged_paths_are_the_files_on_disk() {
	let repository = Repository::new();
	repository.write("both", "base");
	repository.write("removed", "base");
	repository.commit("base");
	repository.run(&["switch", "--quiet", "--create", "other"]);
	repository.write("both", "other");
	repository.write("removed", "other");
	repository.commit("other");
	repository.run(&["switch", "--quiet", "main"]);
	repository.write("both", "main");
	repository.write("removed", "main");
	repository.commit("main");
	drop(
		repository
			.git()
			.call(&["merge", "--quiet", "other"])
			.unwrap_err(),
	);
	repository.write("both", "half resolved");
	fs::remove_file(repository.path("removed")).unwrap();
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("both", file("half resolved"))])
	);
}

#[test]
fn many_files_are_read_and_the_index_is_never_written() {
	let repository = Repository::new();
	repository.write("tracked", "1");
	repository.commit("one");
	let index = repository.path(".git/index");
	let before = fs::read(&index).unwrap();
	repository.write("tracked", "1");
	for number in 0..100_u32 {
		repository.write(&format!("untracked/{number}"), &number.to_string());
	}
	let tree = repository.worktree_tree();
	assert_eq!(tree.len(), 101);
	assert!(
		(0..100_u32).all(|number| tree.get(format!("untracked/{number}").as_ref())
			== Some(&file(&number.to_string())))
	);
	assert_eq!(fs::read(&index).unwrap(), before);
}
