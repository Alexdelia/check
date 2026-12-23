use std::fs::{self, File};
use std::time::{Duration, UNIX_EPOCH};

use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::git_listing::index_stamp;
use crate::test_support::{Repository, file, tree_of};
use crate::{Git, ObjectFormat, Tree, WorktreeListing};

const INDEX_CALL: [&str; 7] = [
	"git",
	"--git-dir=/g",
	"--work-tree=/nowhere",
	"ls-files",
	"--stage",
	"-v",
	"-z",
];
const STATUS_CALL: [&str; 10] = [
	"git",
	"--git-dir=/g",
	"--work-tree=/nowhere",
	"status",
	"--porcelain=v2",
	"-z",
	"--untracked-files=all",
	"--ignored=no",
	"--ignore-submodules=all",
	"--no-renames",
];

fn listing(capture: &ScriptedCapture) -> Result<WorktreeListing, String> {
	Git::new(
		capture,
		ObjectFormat::Sha1,
		"/g".into(),
		"/g".into(),
		Some("/nowhere".into()),
	)
	.worktree_tree()
	.map_err(|error| error.to_string())
}

fn listed(index: &str, status: &str) -> Result<Tree, String> {
	let capture = ScriptedCapture::default()
		.stdout(&INDEX_CALL, index)
		.stdout(&STATUS_CALL, status);
	scripted(&capture)
}

fn scripted(capture: &ScriptedCapture) -> Result<Tree, String> {
	listing(capture).map(|listed| listed.tree)
}

#[test]
fn file_that_disappears_after_the_listing_is_deleted() {
	let id = file("1").id;
	let index = format!("H 100644 {id} 0\tclean\0H 100644 {id} 0\tchanged\0");
	let status = format!("1 .M N... 100644 100644 100644 {id} {id} changed\0? untracked\0");
	assert_eq!(
		listed(&index, &status).unwrap(),
		tree_of(&[("clean", file("1"))])
	);
}

#[test]
fn untracked_file_that_disappears_is_not_listed() {
	let capture = ScriptedCapture::default()
		.stdout(&INDEX_CALL, "")
		.stdout(&STATUS_CALL, "? untracked\0");
	assert_eq!(listing(&capture).unwrap(), WorktreeListing::default());
}

#[test]
fn unexpected_listing_is_an_error() {
	let id = file("1").id;
	for index in [
		"garbage\0",
		"H 100644 short 0\ta\0",
		&format!("H 040000 {id} 0\ta\0"),
		&format!("H 100644 {id}\ta\0"),
	] {
		let error = listed(index, "").unwrap_err();
		assert!(error.starts_with("`git ls-files"), "{error}");
		assert!(error.ends_with("printed an unexpected answer"), "{error}");
	}
	for status in ["garbage\0", "1 .M short\0", "u UU short\0", "2 R. a\0"] {
		let error = listed("", status).unwrap_err();
		assert!(error.starts_with("`git status"), "{error}");
		assert!(error.ends_with("printed an unexpected answer"), "{error}");
	}
}

#[test]
fn failure_of_either_command_is_an_error() {
	let index_failed = ScriptedCapture::default()
		.code(&INDEX_CALL, 128, "fatal: index")
		.answer(
			&STATUS_CALL,
			Captured {
				code: Some(0_i32),
				..Captured::default()
			},
		);
	assert!(
		scripted(&index_failed)
			.unwrap_err()
			.ends_with("fatal: index")
	);
	let status_failed =
		ScriptedCapture::default()
			.stdout(&INDEX_CALL, "")
			.code(&STATUS_CALL, 128, "fatal: status");
	assert!(
		scripted(&status_failed)
			.unwrap_err()
			.ends_with("fatal: status")
	);
}

#[test]
fn clean_worktree_takes_2_calls() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.commit("one");
	let capture = repository.fresh_capture();
	let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
	assert_eq!(git.worktree_tree().unwrap().tree.len(), 1);
	assert_eq!(capture.call_list().len(), 3);
}

#[test]
fn header_of_status_is_not_a_file() {
	let id = file("1").id;
	let index = format!("H 100644 {id} 0\tclean\0");
	assert_eq!(
		listed(&index, "# stash 1\0").unwrap(),
		tree_of(&[("clean", file("1"))])
	);
}

#[test]
fn any_other_index_has_another_stamp() {
	let repository = Repository::new();
	let git = repository.git();
	let index = repository.path(".git/index");
	let write = |name: &str, content: &str, time: Duration| {
		repository.write(name, content);
		File::options()
			.write(true)
			.open(repository.path(name))
			.unwrap()
			.set_modified(UNIX_EPOCH + time)
			.unwrap();
	};
	write(".git/index", "1", Duration::ZERO);
	let first = index_stamp(&git);
	assert_eq!(index_stamp(&git), first);
	for (content, time) in [
		("longer", Duration::ZERO),
		("2", Duration::from_secs(1)),
		("2", Duration::from_nanos(1)),
	] {
		write(".git/index", content, time);
		assert_ne!(index_stamp(&git), first);
	}
	write(".git/other", "2", Duration::ZERO);
	fs::rename(repository.path(".git/other"), index).unwrap();
	assert_ne!(index_stamp(&git), first);
}
