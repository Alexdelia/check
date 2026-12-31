use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::UNIX_EPOCH;

use tempfile::TempDir;

use crate::change_time::ChangeTime;
use crate::test_support::{Repository, file, tree_of};

fn stage_and_replace_with_the_same_size_and_time(repository: &Repository) {
	for content in ["1", "2"] {
		repository.write("file", content);
		File::options()
			.write(true)
			.open(repository.path("file"))
			.unwrap()
			.set_modified(UNIX_EPOCH)
			.unwrap();
		if content == "1" {
			repository.run(&["add", "file"]);
		}
	}
}

fn seen(path: &Path) -> Option<ChangeTime> {
	fs::symlink_metadata(path)
		.ok()
		.map(|metadata| ChangeTime::of(&metadata))
}

#[test]
fn edit_in_the_second_of_the_index_with_the_old_time_is_seen() {
	let repository = Repository::new();
	stage_and_replace_with_the_same_size_and_time(&repository);
	assert_eq!(repository.worktree_tree(), tree_of(&[("file", file("2"))]));
}

#[test]
fn edit_hidden_by_a_clean_filter_is_seen() {
	let repository = Repository::new();
	repository.write(".gitattributes", "* text=auto\n");
	repository.write("file", "one\n");
	repository.commit("one");
	repository.write("file", "one\r\n");
	assert_eq!(repository.answer(&["diff"]), "");
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[
			(".gitattributes", file("* text=auto\n")),
			("file", file("one\r\n")),
		])
	);
}

#[test]
fn time_of_a_link_is_its_own_and_an_unreachable_file_has_none() {
	let place = TempDir::new().unwrap();
	let path = |name: &str| place.path().join(name);
	fs::write(path("file"), "1").unwrap();
	symlink("nowhere", path("link")).unwrap();
	symlink("loop", path("loop")).unwrap();
	assert!(seen(&path("file")).is_some());
	assert!(seen(&path("link")).is_some());
	assert_eq!(seen(&path("absent")), None);
	assert_eq!(seen(&path("loop/file")), None);
}

#[test]
fn both_halves_of_the_time_count() {
	let parse = |text: &str| ChangeTime::parse(text.as_bytes());
	assert_eq!(parse("12:34"), parse("12:34"));
	assert_ne!(parse("12:34"), parse("12:35"));
	assert_ne!(parse("12:34"), parse("13:34"));
	for text in ["", "12", "12:", ":12", "12:3x"] {
		assert_eq!(parse(text), None, "{text}");
	}
}
