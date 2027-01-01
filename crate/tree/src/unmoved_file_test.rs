use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::test_support::Repository;

const NAME_LIST: [&str; 3] = ["a.txt", "b.txt", "c.txt"];

fn crlf_repository(rule: &str) -> Repository {
	let repository = Repository::new();
	repository.write(".gitattributes", rule);
	for name in NAME_LIST {
		repository.write(name, "one\r\ntwo\r\n");
	}
	repository.commit("one");
	repository
}

fn unmoved(repository: &Repository) -> BTreeMap<PathBuf, Vec<u8>> {
	let git = repository.git();
	let judged = git.index_tree(None).unwrap();
	let path_list = [&NAME_LIST[..], &["absent"]].concat();
	git.unmoved_map(
		None,
		&judged,
		&path_list.into_iter().map(PathBuf::from).collect::<Vec<_>>(),
	)
	.unwrap()
}

#[test]
fn line_end_of_the_disk_is_no_edit() {
	for rule in ["*.txt text eol=crlf\n", "* text=auto\n"] {
		let repository = crlf_repository(rule);
		repository.write("a.txt", "one\r\ntwo\r\n");
		repository.write("b.txt", "one\r\ntwo\r\nthree\r\n");
		repository.write("c.txt", "one\ntwo\n");
		let map = unmoved(&repository);
		assert_eq!(map.len(), 2, "{rule}");
		assert_eq!(map[Path::new("a.txt")], b"one\r\ntwo\r\n");
		assert_eq!(map[Path::new("c.txt")], b"one\ntwo\n");
	}
}

#[test]
fn line_end_that_git_keeps_is_an_edit() {
	let repository = crlf_repository("");
	assert_eq!(unmoved(&repository).len(), 3);
	repository.write("a.txt", "one\ntwo\n");
	assert!(!unmoved(&repository).contains_key(Path::new("a.txt")));
}

#[test]
fn other_mode_link_and_missing_file_are_left_out() {
	let repository = crlf_repository("*.txt text eol=crlf\n");
	repository.set_mode("a.txt", 0o755);
	fs::remove_file(repository.path("b.txt")).unwrap();
	symlink("a.txt", repository.path("b.txt")).unwrap();
	fs::remove_file(repository.path("c.txt")).unwrap();
	assert_eq!(unmoved(&repository).len(), 0);
}

#[test]
fn file_staged_after_the_judged_tree_is_left_out() {
	let repository = crlf_repository("*.txt text eol=crlf\n");
	let git = repository.git();
	let judged = git.index_tree(None).unwrap();
	repository.write("a.txt", "other\r\n");
	repository.run(&["add", "a.txt"]);
	let map = git
		.unmoved_map(None, &judged, &NAME_LIST.map(PathBuf::from))
		.unwrap();
	assert_eq!(
		map.into_keys().collect::<Vec<_>>(),
		["b.txt", "c.txt"].map(PathBuf::from)
	);
}

#[test]
fn file_written_again_with_its_content_is_unmoved_whatever_the_index_holds() {
	let repository = crlf_repository("*.txt text eol=crlf\n");
	let git = repository.git();
	let judged = git.worktree_tree().unwrap().tree;
	repository.write("a.txt", "one\r\ntwo\r\n");
	repository.write("b.txt", "other\r\n");
	repository.run(&["add", "b.txt"]);
	fs::remove_file(repository.path("c.txt")).unwrap();
	let path_list = [&NAME_LIST[..], &["absent"]].concat();
	let unmoved_set = git
		.unmoved_set(
			&judged,
			&path_list.into_iter().map(PathBuf::from).collect::<Vec<_>>(),
		)
		.unwrap();

	assert_eq!(unmoved_set, [PathBuf::from("a.txt")].into());
}
