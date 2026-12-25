use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::test_support::{Repository, file, tree_of};
use crate::{Entry, EntryKind, ObjectId};

fn conflicted() -> Repository {
	let repository = Repository::new();
	repository.write("z", "base");
	repository.write("a file", "base");
	repository.commit("base");
	repository.run(&["switch", "--quiet", "--create", "other"]);
	repository.write("a file", "other");
	repository.write("z", "other");
	repository.commit("other");
	repository.run(&["switch", "--quiet", "main"]);
	repository.write("a file", "main");
	repository.write("z", "main");
	repository.commit("main");
	let merged = repository.git().call(&["merge", "--quiet", "other"]);
	drop(merged.unwrap_err());
	repository
}

#[test]
fn commit_tree_holds_every_kind_of_entry() {
	let repository = Repository::new();
	repository.write("folder/file with space", "1");
	repository.write("run", "2");
	repository.set_mode("run", 0o755);
	symlink("folder", repository.path("link")).unwrap();
	repository.run(&["add", "--all"]);
	let submodule = ObjectId::parse("1".repeat(40).as_bytes()).unwrap();
	repository.run(&[
		"update-index",
		"--add",
		"--cacheinfo",
		&format!("160000,{submodule},module"),
	]);
	let head = repository.commit_index_id("one");
	let expected = tree_of(&[
		("folder/file with space", file("1")),
		(
			"link",
			Entry {
				kind: EntryKind::Symlink,
				..file("folder")
			},
		),
		(
			"module",
			Entry {
				id: submodule,
				kind: EntryKind::Submodule,
			},
		),
		(
			"run",
			Entry {
				kind: EntryKind::Executable,
				..file("2")
			},
		),
	]);
	let git = repository.git();
	assert_eq!(git.commit_tree(&head).unwrap(), expected);
	assert_eq!(git.index_tree(None).unwrap(), expected);
	drop(git.commit_tree(&submodule).unwrap_err());
}

#[test]
fn index_tree_is_what_would_be_committed() {
	let repository = Repository::new();
	repository.write("kept", "1");
	repository.write("empty", "");
	repository.write("deleted", "1");
	repository.commit("one");
	repository.write("staged", "staged");
	repository.run(&["add", "staged"]);
	repository.write("staged", "later");
	repository.write("untracked", "1");
	repository.write("intended", "1");
	repository.run(&["add", "--intent-to-add", "intended"]);
	repository.run(&["rm", "--quiet", "--cached", "deleted"]);
	repository.run(&["config", "diff.ignoreSubmodules", "all"]);
	repository.run(&["config", "diff.noprefix", "true"]);
	let expected = tree_of(&[
		("empty", file("")),
		("kept", file("1")),
		("staged", file("staged")),
	]);
	let git = repository.git();
	assert_eq!(git.index_tree(None).unwrap(), expected);
	let written = git.write_index(None).unwrap();
	assert_eq!(git.commit_tree(&written).unwrap(), expected);
}

#[test]
fn index_file_replaces_the_index() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.run(&["add", "file"]);
	let staged = fs::read(repository.path(".git/index")).unwrap();
	fs::write(repository.path(".git/other"), staged).unwrap();
	repository.write("file", "2");
	repository.run(&["add", "file"]);
	let git = repository.git();
	let expected = tree_of(&[("file", file("1"))]);
	for index in [Path::new(".git/other"), &repository.path(".git/other")] {
		assert_eq!(git.index_tree(Some(index)).unwrap(), expected);
		let written = git.write_index(Some(index)).unwrap();
		assert_eq!(git.commit_tree(&written).unwrap(), expected);
	}
	assert_eq!(
		git.index_tree(None).unwrap(),
		tree_of(&[("file", file("2"))])
	);
}

#[test]
fn change_after_the_written_tree_is_named() {
	let repository = Repository::new();
	repository.write("a", "1");
	repository.write("b", "1");
	repository.run(&["add", "--all"]);
	let git = repository.git();
	let written = git.write_index(None).unwrap();
	let changed = || git.staged_change(&written, None).unwrap();
	assert_eq!(changed(), None);
	repository.write("a", "2");
	repository.write("new", "1");
	repository.run(&["add", "--intent-to-add", "new"]);
	assert_eq!(changed(), None);
	let _: u64 = fs::copy(repository.path(".git/index"), repository.path(".git/other")).unwrap();
	repository.run(&["add", "new"]);
	assert_eq!(changed().as_deref(), Some(Path::new("new")));
	repository.run(&["rm", "--quiet", "--cached", "new", "b"]);
	assert_eq!(changed().as_deref(), Some(Path::new("b")));
	assert_eq!(
		git.staged_change(&written, Some(Path::new(".git/other")))
			.unwrap(),
		None
	);
}

#[test]
fn unmerged_path_is_named() {
	let repository = conflicted();
	let git = repository.git();
	let error = git.index_tree(None).unwrap_err();
	assert_eq!(error.to_string(), "`a file` is not merged");
	let written = git.write_index(None).unwrap_err().to_string();
	assert!(written.contains("a file: unmerged"), "{written}");
}

#[test]
fn write_index_leaves_the_index_alone_even_when_locked() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.run(&["add", "file"]);
	let index = repository.path(".git/index");
	let before = fs::read(&index).unwrap();
	fs::write(repository.path(".git/index.lock"), "").unwrap();
	let written = repository.git().write_index(None).unwrap();
	assert_eq!(
		repository.git().commit_tree(&written).unwrap(),
		tree_of(&[("file", file("1"))])
	);
	assert_eq!(fs::read(&index).unwrap(), before);
}

#[test]
fn empty_repository_has_an_empty_index() {
	for format in ["sha1", "sha256"] {
		let repository = Repository::with_format(format);
		let git = repository.git();
		assert!(git.index_tree(None).unwrap().is_empty());
		let written = git.write_index(None).unwrap();
		assert_eq!(written, ObjectId::of_empty_tree(git.format()));
	}
}

#[test]
fn unreadable_index_is_an_error_naming_it() {
	let repository = Repository::new();
	let error = repository
		.git()
		.write_index(Some(repository.root()))
		.unwrap_err();
	assert!(
		error
			.to_string()
			.contains(repository.root().to_str().unwrap()),
		"{error}"
	);
}

#[test]
fn submodule_that_git_was_told_to_ignore_is_in_the_index() {
	let repository = Repository::new();
	let commit_id = "1".repeat(40);
	repository.write(
		".gitmodules",
		"[submodule \"module\"]\n\tpath = module\n\turl = ./gone\n\tignore = all\n",
	);
	repository.run(&["add", ".gitmodules"]);
	repository.run(&[
		"update-index",
		"--add",
		"--cacheinfo",
		&format!("160000,{commit_id},module"),
	]);
	let tree = repository.git().index_tree(None).unwrap();
	assert_eq!(
		tree.get(Path::new("module")).map(|entry| entry.kind),
		Some(EntryKind::Submodule)
	);
}
