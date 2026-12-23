use std::fs;
use std::os::unix::fs::symlink;

use crate::ObjectId;
use crate::test_support::{Repository, SnapshotDirectory};

fn opened() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write(".gitignore", "target\n");
	repository.write("folder/file", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	(repository, directory, commit)
}

fn write(directory: &SnapshotDirectory, path: &str, content: &str) {
	let file = directory.file(path);
	fs::create_dir_all(file.parent().unwrap()).unwrap();
	fs::write(file, content).unwrap();
}

#[test]
fn leftover_hidden_by_an_untracked_ignore_file_goes_away() {
	let (repository, directory, commit) = opened();
	write(&directory, "folder/.gitignore", "*\n");
	write(&directory, "folder/leftover", "1");
	write(&directory, "untracked/.gitignore", "*.log\n");
	write(&directory, "untracked/a.log", "1");
	drop(directory.open(&repository, &commit));
	for path in ["folder/.gitignore", "folder/leftover", "untracked"] {
		assert!(!directory.file(path).exists(), "{path}");
	}
}

#[test]
fn leftover_hidden_by_an_ignore_file_that_was_hidden_too_goes_away() {
	let (repository, directory, commit) = opened();
	write(&directory, "untracked/.gitignore", "below\n");
	write(&directory, "untracked/below/.gitignore", "*.txt\n");
	write(&directory, "untracked/below/a.txt", "1");
	drop(directory.open(&repository, &commit));
	assert!(!directory.file("untracked").exists());
}

#[test]
fn leftover_hidden_by_the_rules_of_the_user_goes_away() {
	let (repository, directory, commit) = opened();
	let user_rule = repository.outside("config/git/ignore");
	fs::create_dir_all(user_rule.parent().unwrap()).unwrap();
	fs::write(user_rule, "*.user\n").unwrap();
	repository.write(".git/info/exclude", "*.tmp\n");
	write(&directory, "folder/a.tmp", "1");
	write(&directory, "folder/a.user", "1");
	drop(directory.open(&repository, &commit));
	assert!(!directory.file("folder/a.tmp").exists());
	assert!(!directory.file("folder/a.user").exists());
}

#[test]
fn cache_that_ignores_itself_or_is_ignored_by_the_tree_stays() {
	let (repository, directory, commit) = opened();
	for path in [
		"tool-cache/entry",
		"folder/tool-cache/entry",
		"target/entry",
	] {
		write(&directory, path, "warm");
		let ignore_file = directory.file(path).with_file_name(".gitignore");
		fs::write(ignore_file, "*\n").unwrap();
	}
	drop(directory.open(&repository, &commit));
	for path in [
		"tool-cache/entry",
		"folder/tool-cache/entry",
		"target/entry",
		"target/.gitignore",
	] {
		assert!(directory.file(path).exists(), "{path}");
	}
}

#[test]
fn repository_created_by_a_tool_in_a_tracked_folder_goes_away() {
	let (repository, directory, commit) = opened();
	for folder in ["", "folder"] {
		let place = directory.file(folder);
		repository.run(&["init", "--quiet", place.to_str().unwrap()]);
		assert!(place.join(".git").exists());
	}
	directory.assert_holds(&repository, &commit);
	assert!(!directory.file(".git").exists());
	assert!(!directory.file("folder/.git").exists());
}

#[test]
fn nothing_is_removed_through_a_symlink() {
	let (repository, directory, commit) = opened();
	let outside = repository.outside("outside");
	fs::create_dir_all(&outside).unwrap();
	fs::write(outside.join(".gitignore"), "1").unwrap();
	fs::remove_dir_all(directory.file("folder")).unwrap();
	symlink(&outside, directory.file("folder")).unwrap();
	directory.assert_holds(&repository, &commit);
	assert!(outside.join(".gitignore").exists());
}

#[test]
fn folder_of_the_tree_named_like_an_ignore_file_keeps_its_time() {
	let repository = Repository::new();
	repository.write("folder/.gitattributes/file", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	let before = directory.stamp("folder/.gitattributes/file");
	directory.assert_holds(&repository, &commit);
	assert_eq!(directory.stamp("folder/.gitattributes/file"), before);
}
