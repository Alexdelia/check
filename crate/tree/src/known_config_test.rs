use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use crate::test_support::{KnownWorktree, Repository};

const BY_IGNORE: &str = "[core]\n\texcludesFile = ~/dotfile/ignore\n";
const BY_OTHER: &str = "[core]\n\texcludesFile = ~/dotfile/other\n";

fn dotfile(known: &KnownWorktree, name: &str) -> PathBuf {
	known.repository.outside("dotfile").join(name)
}

fn put(known: &KnownWorktree, name: &str, content: &str) {
	fs::write(dotfile(known, name), content).unwrap();
}

fn worktree() -> KnownWorktree {
	let known = KnownWorktree::of(Repository::with_user_config());
	let repository = &known.repository;
	repository.write("one.rs", "one");
	repository.commit("first");
	repository.write("secret.txt", "secret");
	fs::create_dir_all(repository.outside("dotfile")).unwrap();
	put(&known, "ignore", "secret.txt\n");
	put(&known, "other", "nothing\n");
	known.agree("clean");
	known
}

#[test]
fn setting_of_the_user_behind_a_link() {
	let known = worktree();
	put(&known, "gitconfig", BY_IGNORE);
	symlink("dotfile/gitconfig", known.repository.outside(".gitconfig")).unwrap();
	known.agree("appears");
	put(&known, "ignore", "nothing\n");
	known.agree("ignore file edited");
	put(&known, "other", "secret.txt\n");
	put(&known, "gitconfig", BY_OTHER);
	known.agree("edited behind the link");
	fs::remove_file(known.repository.outside(".gitconfig")).unwrap();
	known.agree("removed");
}

#[test]
fn included_setting() {
	let known = worktree();
	let include = format!(
		"[includeIf \"gitdir:{root}/\"]\n\tpath = dotfile/work\n",
		root = known.repository.root().display()
	);
	fs::write(known.repository.outside(".gitconfig"), include).unwrap();
	known.agree("missing file included");
	put(&known, "work", BY_IGNORE);
	known.agree("included file appears");
	put(&known, "work", BY_OTHER);
	known.agree("included file edited");
}

#[test]
fn setting_that_depends_on_the_branch_is_never_remembered() {
	let known = worktree();
	put(&known, "work", BY_IGNORE);
	fs::write(
		known.repository.outside(".gitconfig"),
		"[includeIf \"onbranch:main\"]\n\tpath = dotfile/work\n",
	)
	.unwrap();
	known.agree("on the branch");
	known
		.repository
		.run(&["switch", "--quiet", "--create", "other"]);
	known.agree("on another branch");
}

#[test]
fn setting_of_the_repository() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["config", "core.excludesFile", "~/dotfile/ignore"]);
	known.agree("set");
	repository.run(&["config", "extensions.worktreeConfig", "true"]);
	known.agree("a setting per worktree is allowed");
	repository.run(&[
		"config",
		"--worktree",
		"core.excludesFile",
		"~/dotfile/other",
	]);
	known.agree("and made");
}
