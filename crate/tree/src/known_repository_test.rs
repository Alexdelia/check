use std::fs;
use std::path::{Path, PathBuf};

use crate::test_support::KnownWorktree;

fn worktree() -> KnownWorktree {
	let known = KnownWorktree::new();
	let repository = &known.repository;
	repository.write("tracked/file", "tracked");
	repository.commit("first");
	repository.write("nested/n.txt", "n");
	known.agree("clean");
	known
}

fn with_nested_commit(known: &KnownWorktree) -> PathBuf {
	let nested = known.repository.path("nested");
	known.repository.run_in(&nested, &["init", "--quiet"]);
	known.repository.run_in(&nested, &["add", "--all"]);
	known
		.repository
		.run_in(&nested, &["commit", "--quiet", "--message", "nested"]);
	nested
}

#[test]
fn nested_repository_comes() {
	let known = worktree();
	let repository = &known.repository;
	let nested = repository.path("nested");
	fs::create_dir_all(nested.join(".git")).unwrap();
	known.agree("empty .git folder");
	repository.run_in(&nested, &["init", "--quiet"]);
	known.agree("repository without commit");
	repository.run_in(&nested, &["add", "--all"]);
	repository.run_in(&nested, &["commit", "--quiet", "--message", "nested"]);
	known.agree("repository with a commit");
}

#[test]
fn nested_repository_breaks_and_goes() {
	let known = worktree();
	let nested = with_nested_commit(&known);
	fs::rename(nested.join(".git/HEAD"), nested.join(".git/HEAD.old")).unwrap();
	known.agree("repository without HEAD");
	fs::rename(nested.join(".git/HEAD.old"), nested.join(".git/HEAD")).unwrap();
	known.agree("HEAD is back");
	fs::remove_dir_all(nested.join(".git")).unwrap();
	known.agree("a plain folder again");
}

#[test]
fn repository_in_a_tracked_and_in_an_ignored_folder() {
	let known = worktree();
	let repository = &known.repository;
	repository.run_in(&repository.path("tracked"), &["init", "--quiet"]);
	known.agree("made in a tracked folder");
	fs::remove_dir_all(repository.path("tracked/.git")).unwrap();
	known.agree("and removed");
	repository.write(".gitignore", "nested/\n");
	repository.run_in(&repository.path("nested"), &["init", "--quiet"]);
	known.agree("made in an ignored folder");
	fs::remove_file(repository.path(".gitignore")).unwrap();
	known.agree("the folder is no longer ignored");
}

#[test]
fn worktree_inside_and_beside() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["worktree", "add", "--quiet", "side", "-b", "side"]);
	repository.write("side/new.txt", "new");
	known.agree("worktree inside");
	fs::remove_dir_all(repository.path(".git/worktrees/side")).unwrap();
	known.agree("forgotten by git");
	let beside = repository.outside("beside");
	let place = beside.to_str().unwrap();
	repository.run(&["worktree", "add", "--quiet", place, "-b", "beside"]);
	known.agree_at(&beside, "worktree beside, memory of the other one");
	known.agree("this one again");
}

#[test]
fn submodule() {
	let known = worktree();
	let repository = &known.repository;
	drop(with_nested_commit(&known));
	repository.run(&["-c", "advice.addEmbeddedRepo=false", "add", "nested"]);
	known.agree("submodule");
	repository.write("nested/n.txt", "edited");
	known.agree("submodule edited");
	repository.run(&["rm", "--quiet", "--force", "--cached", "nested"]);
	known.agree("no longer in the index");
}

#[test]
fn submodule_only_the_index_knows() {
	let known = worktree();
	let repository = &known.repository;
	let link = format!("160000,{head},nested", head = repository.head());
	repository.run(&["update-index", "--add", "--cacheinfo", &link]);
	known.agree("only the index says it is a submodule");
	repository.run(&["rm", "--quiet", "--force", "--cached", "nested"]);
	known.agree("and no longer");
}

#[test]
fn store_of_another_version_control_system() {
	let known = worktree();
	let repository = &known.repository;
	repository.write(".hg/tracked", "1");
	repository.run(&["add", "--all", ".hg"]);
	repository.write(".hg/untracked", "1");
	repository.write("sub/.svn/entries", "1");
	repository.write("sub/kept", "1");
	known.agree("store");
	repository.write(".hg/later", "1");
	known.agree("store changed");
}

#[test]
fn nested_repository_goes_beside_an_untracked_cache() {
	let known = worktree();
	let repository = &known.repository;
	let nested = with_nested_commit(&known);
	repository.run(&["config", "core.untrackedCache", "true"]);
	repository.run(&["config", "status.showUntrackedFiles", "all"]);
	repository.run(&["update-index", "--force-untracked-cache"]);
	repository.run(&["status", "--porcelain"]);
	repository.run(&["status", "--porcelain"]);
	fs::remove_dir_all(nested.join(".git")).unwrap();
	let listing = repository.git().worktree_tree().unwrap();
	assert!(listing.tree.contains(Path::new("nested/n.txt")));
	known.agree("the nested repository is gone");
}
