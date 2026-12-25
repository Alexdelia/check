use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::time::UNIX_EPOCH;

use sha1::{Digest as _, Sha1};

use crate::test_support::{Repository, file, program_on_path, tree_of};
use crate::{Entry, EntryKind};

const CHANGE_TIME_POSITION: usize = 12;
const CHECKSUM_SIZE: usize = 20;

fn age_change_time_of_the_only_entry(repository: &Repository) {
	let path = repository.path(".git/index");
	let mut index = fs::read(&path).unwrap();
	index[CHANGE_TIME_POSITION..][..4].copy_from_slice(&[0; 4]);
	let (content, checksum) = index.split_last_chunk_mut::<CHECKSUM_SIZE>().unwrap();
	checksum.copy_from_slice(&Sha1::digest(content));
	fs::write(path, index).unwrap();
}

fn write_long_ago(repository: &Repository, path: &str, content: &str) {
	repository.write(path, content);
	File::options()
		.write(true)
		.open(repository.path(path))
		.unwrap()
		.set_modified(UNIX_EPOCH)
		.unwrap();
}

#[test]
fn user_configuration_changes_nothing() {
	let repository = Repository::new();
	repository.write(
		"caf\u{e9}/old",
		"a long enough content to look like a rename\n",
	);
	repository.write("clean", "1");
	repository.commit("one");
	repository.write("clean", "put away");
	repository.run(&["stash", "--quiet"]);
	fs::rename(
		repository.path("caf\u{e9}/old"),
		repository.path("caf\u{e9}/new"),
	)
	.unwrap();
	repository.run(&["add", "--intent-to-add", "caf\u{e9}/new"]);
	repository.write("untracked/file", "1");
	let expected = repository.worktree_tree();
	assert_eq!(expected.len(), 3);
	for (key, value) in [
		("status.showUntrackedFiles", "no"),
		("status.renames", "copies"),
		("status.branch", "true"),
		("status.showStash", "true"),
		("status.short", "true"),
		("status.relativePaths", "false"),
		("core.quotePath", "true"),
		("core.untrackedCache", "true"),
		("core.fsmonitor", "/nowhere/monitor"),
		("diff.renames", "copies"),
		("diff.ignoreSubmodules", "all"),
		("diff.noprefix", "true"),
		("diff.external", "/nowhere/diff"),
		("color.ui", "always"),
	] {
		repository.run(&["config", key, value]);
	}
	assert_eq!(repository.worktree_tree(), expected);
}

#[test]
fn file_replaced_by_one_of_same_size_and_time_is_seen() {
	let repository = Repository::new();
	repository.run(&["config", "core.trustctime", "false"]);
	repository.run(&["config", "core.checkStat", "minimal"]);
	let replace = |content: &str| {
		write_long_ago(&repository, "new", content);
		fs::rename(repository.path("new"), repository.path("file")).unwrap();
	};
	replace("1");
	repository.commit("one");
	replace("2");
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(repository.worktree_tree(), tree_of(&[("file", file("2"))]));
}

#[test]
fn file_edited_in_place_with_the_same_size_and_time_is_seen() {
	let repository = Repository::new();
	repository.run(&["config", "core.trustctime", "false"]);
	write_long_ago(&repository, "file", "1");
	repository.commit("one");
	write_long_ago(&repository, "file", "2");
	age_change_time_of_the_only_entry(&repository);
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(repository.worktree_tree(), tree_of(&[("file", file("2"))]));
}

#[test]
fn file_that_the_monitor_of_the_user_overlooks_is_seen() {
	let repository = Repository::new();
	write_long_ago(&repository, "file", "1");
	repository.commit("one");
	let monitor = repository.path(".git/monitor");
	repository.write(
		".git/monitor",
		&format!(
			"#!{bash}\nprintf 'token\0'\n",
			bash = program_on_path("bash").display()
		),
	);
	repository.set_mode(".git/monitor", 0o755);
	repository.run(&["config", "core.fsmonitor", monitor.to_str().unwrap()]);
	for _ in 0..2_u8 {
		assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	}
	repository.write("file", "changed");
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("file", file("changed"))])
	);
}

#[test]
fn mode_change_is_seen_even_when_git_was_told_to_ignore_it() {
	let repository = Repository::new();
	repository.write("run", "1");
	repository.commit("one");
	repository.run(&["config", "core.fileMode", "false"]);
	repository.set_mode("run", 0o755);
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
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
fn name_that_differs_only_by_case_is_another_file() {
	let repository = Repository::new();
	repository.write("readme", "1");
	repository.commit("one");
	repository.run(&["config", "core.ignoreCase", "true"]);
	repository.write("README", "2");
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("README", file("2")), ("readme", file("1"))])
	);
}

#[test]
fn file_that_stands_for_a_symlink_is_a_file() {
	let repository = Repository::new();
	symlink("nowhere", repository.path("link")).unwrap();
	repository.commit("one");
	repository.run(&["config", "core.symlinks", "false"]);
	fs::remove_file(repository.path("link")).unwrap();
	repository.write("link", "nowhere");
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("link", file("nowhere"))])
	);
}
