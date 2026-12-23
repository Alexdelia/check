use std::fs;
use std::os::unix::fs::symlink;

use crate::test_support::{IsolatedCapture, Repository, SnapshotDirectory};
use crate::{Git, ObjectId, Snapshot};

const CRLF_RULE: &str = "*.txt text eol=crlf\n";

fn text_after(
	repository: &Repository,
	directory: &SnapshotDirectory,
	commit: &ObjectId,
) -> Vec<u8> {
	drop(directory.open(repository, commit));
	fs::read(directory.file("a.txt")).unwrap()
}

fn with_text() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write("a.txt", "one\ntwo\n");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	(repository, directory, commit)
}

#[test]
fn attributes_alone_rewrite_the_files_and_keep_the_ignored_ones() {
	let (repository, directory, plain) = with_text();
	repository.write(".gitignore", "target\n");
	repository.write("forced", "1");
	let ignoring = repository.commit_id("ignore target");
	repository.write(".gitattributes", CRLF_RULE);
	let converted = repository.commit_id("convert");
	assert_eq!(
		text_after(&repository, &directory, &ignoring),
		b"one\ntwo\n"
	);
	fs::write(directory.file("target"), "warm").unwrap();
	assert_eq!(
		text_after(&repository, &directory, &converted),
		b"one\r\ntwo\r\n"
	);
	assert!(directory.file("target").exists());
	let before = directory.stamp("a.txt");
	drop(directory.open(&repository, &converted));
	assert_eq!(directory.stamp("a.txt"), before);
	assert_eq!(text_after(&repository, &directory, &plain), b"one\ntwo\n");
}

#[test]
fn attributes_left_by_a_tool_convert_nothing() {
	let (repository, directory, first) = with_text();
	repository.write("a.txt", "three\n");
	let second = repository.commit_id("two");
	drop(directory.open(&repository, &first));
	fs::write(directory.file(".gitattributes"), CRLF_RULE).unwrap();
	assert_eq!(text_after(&repository, &directory, &second), b"three\n");
}

#[test]
fn line_ending_never_depends_on_the_configuration() {
	for (key, value) in [("core.autocrlf", "true"), ("core.eol", "crlf")] {
		let repository = Repository::new();
		repository.write(".gitattributes", "*.txt text\n");
		repository.write("a.txt", "one\n");
		repository.write("other", "one\n");
		let commit = repository.commit_id("one");
		repository.run(&["config", key, value]);
		let directory = SnapshotDirectory::new(&repository);
		assert_eq!(text_after(&repository, &directory, &commit), b"one\n");
		assert_eq!(fs::read(directory.file("other")).unwrap(), b"one\n");
	}
}

#[test]
fn attributes_of_the_user_convert_nothing() {
	let (repository, directory, commit) = with_text();
	let user_rule = repository.outside("config/git/attributes");
	fs::create_dir_all(user_rule.parent().unwrap()).unwrap();
	fs::write(user_rule, CRLF_RULE).unwrap();
	assert_eq!(text_after(&repository, &directory, &commit), b"one\ntwo\n");
}

#[test]
fn inherited_attribute_source_converts_nothing() {
	let (repository, directory, _) = with_text();
	repository.write(".gitattributes", CRLF_RULE);
	let converting = repository.commit_id("convert");
	fs::remove_file(repository.path(".gitattributes")).unwrap();
	let commit = repository.commit_id("plain");
	let hostile: IsolatedCapture = repository
		.fresh_capture()
		.inheriting("GIT_ATTR_SOURCE", converting.to_string());
	let git = Git::discover(&hostile, repository.root()).unwrap().unwrap();
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap());
	assert_eq!(fs::read(directory.file("a.txt")).unwrap(), b"one\ntwo\n");
}

#[test]
fn symlink_is_a_symlink_even_when_git_was_told_there_are_none() {
	let repository = Repository::new();
	symlink("nowhere", repository.path("link")).unwrap();
	let commit = repository.commit_id("one");
	repository.run(&["config", "core.symlinks", "false"]);
	SnapshotDirectory::new(&repository).assert_holds(&repository, &commit);
}

#[test]
fn replaced_object_is_never_written() {
	let (repository, directory, commit) = with_text();
	repository.write("other", "replaced\n");
	repository.commit("two");
	repository.run(&["replace", "HEAD~1:a.txt", "HEAD:other"]);
	assert_eq!(text_after(&repository, &directory, &commit), b"one\ntwo\n");
}
