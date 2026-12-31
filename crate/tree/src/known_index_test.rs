use std::fs;

use crate::test_support::{KnownWorktree, Repository};

fn filled(repository: Repository) -> KnownWorktree {
	repository.write("source/one.rs", "one");
	repository.write("source/deep/two.rs", "two");
	repository.write("document/text.md", "text");
	repository.commit("first");
	let known = KnownWorktree::of(repository);
	known.agree("clean");
	known
}

fn worktree() -> KnownWorktree {
	filled(Repository::new())
}

#[test]
fn file_git_was_told_not_to_look_at() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["update-index", "--assume-unchanged", "source/one.rs"]);
	repository.write("source/one.rs", "assumed");
	known.agree("assume-unchanged file edited");
	repository.run(&["update-index", "--skip-worktree", "document/text.md"]);
	repository.write("document/text.md", "skipped");
	known.agree("skip-worktree file edited");
	repository.write("later.rs", "later");
	repository.run(&["add", "--intent-to-add", "later.rs"]);
	known.agree("intent to add");
}

#[test]
fn conflict() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["switch", "--quiet", "--create", "other"]);
	repository.write("source/one.rs", "theirs");
	repository.commit("theirs");
	repository.run(&["switch", "--quiet", "main"]);
	repository.write("source/one.rs", "ours");
	repository.commit("ours");
	repository.run(&[
		"-c",
		"merge.conflictStyle=merge",
		"merge-tree",
		"main~1",
		"main",
		"other",
	]);
	repository.run(&["read-tree", "-m", "main~1", "main", "other"]);
	assert_ne!(repository.answer(&["ls-files", "--unmerged"]), "");
	known.agree("merge conflict");
	repository.run(&["reset", "--quiet", "--hard"]);
	known.agree("merge stopped");
}

#[test]
fn every_form_of_the_index() {
	let known = worktree();
	let repository = &known.repository;
	for version in ["4", "3", "2"] {
		repository.run(&["update-index", "--index-version", version]);
		known.agree(version);
		repository.write(&format!("source/{version}.rs"), version);
		repository.run(&["add", "--all"]);
		known.agree("file added");
	}
	repository.run(&["update-index", "--split-index"]);
	known.agree("split index");
	repository.write("source/split.rs", "split");
	repository.run(&["add", "--all"]);
	known.agree("file added to the split index");
	repository.run(&["update-index", "--no-split-index"]);
	known.agree("whole index again");
}

#[test]
fn sparse_checkout() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["sparse-checkout", "set", "--no-cone", "/*", "!/document/"]);
	known.agree("by pattern");
	repository.run(&[
		"sparse-checkout",
		"set",
		"--cone",
		"--sparse-index",
		"source",
	]);
	known.agree("sparse index");
	repository.run(&["sparse-checkout", "disable"]);
	known.agree("off");
}

#[test]
fn sha_256() {
	let known = filled(Repository::with_format("sha256"));
	let repository = &known.repository;
	repository.write("source/three.rs", "three");
	repository.run(&["add", "--all"]);
	known.agree("file added");
}

#[test]
fn file_converted_at_checkout_and_index_gone() {
	let known = worktree();
	let repository = &known.repository;
	repository.write(".gitattributes", "*.rs text eol=crlf\n");
	repository.write("source/one.rs", "one\n");
	repository.run(&["add", "--all"]);
	fs::remove_file(repository.path("source/one.rs")).unwrap();
	repository.run(&["checkout", "--quiet", "--", "source/one.rs"]);
	assert_eq!(
		fs::read(repository.path("source/one.rs")).unwrap(),
		b"one\r\n"
	);
	known.agree("line ends made at checkout");
	fs::remove_file(repository.path(".git/index")).unwrap();
	known.agree("no index");
}
