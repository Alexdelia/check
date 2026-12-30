use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::git_listing::{STATUS_CONFIG_LIST, index_stamp};
use crate::test_support::{Repository, file, steady_answer, tree_of};
use crate::{Git, ObjectFormat, Tree, WorktreeListing};

const INDEX_COMMAND: [&str; 5] = ["ls-files", "--stage", "-v", "-z", "--debug"];
const STATUS_COMMAND: [&str; 7] = [
	"status",
	"--porcelain=v2",
	"-z",
	"--untracked-files=all",
	"--ignored=no",
	"--ignore-submodules=all",
	"--no-renames",
];

fn failed(message: &str) -> Captured {
	Captured {
		code: Some(128),
		stderr: message.into(),
		..Captured::default()
	}
}

fn listed(index: &str, status: &str) -> Result<Tree, String> {
	listed_in(Path::new("/nowhere"), passed(index), passed(status)).map(|listing| listing.tree)
}

fn listed_in(root: &Path, index: Captured, status: Captured) -> Result<WorktreeListing, String> {
	let work_tree = format!("--work-tree={root}", root = root.display());
	let place_list = ["--git-dir=/g", work_tree.as_str()];
	let listed_index = steady_answer(
		ScriptedCapture::default(),
		&place_list,
		&[],
		&INDEX_COMMAND,
		index,
	);
	let capture = steady_answer(
		listed_index,
		&place_list,
		&STATUS_CONFIG_LIST,
		&STATUS_COMMAND,
		status,
	);
	Git::new(
		&capture,
		ObjectFormat::Sha1,
		"/g".into(),
		"/g".into(),
		Some(root.into()),
	)
	.worktree_tree()
	.map_err(|error| error.to_string())
}

fn passed(output: &str) -> Captured {
	Captured {
		code: Some(0),
		stdout: output.into(),
		..Captured::default()
	}
}

fn record(header: &str, change_time: &str) -> String {
	format!(
		"{header}\0  ctime: {change_time}\n  mtime: 0:0\n  dev: 0\tino: 0\n  uid: 0\tgid: 0\n  size: 0\tflags: 0\n"
	)
}

#[test]
fn file_that_disappears_after_the_listing_is_deleted() {
	let repository = Repository::new();
	repository.write("clean", "not read, its time is the one of the index");
	let metadata = fs::metadata(repository.path("clean")).unwrap();
	let change_time = format!("{}:{}", metadata.ctime(), metadata.ctime_nsec());
	let id = file("1").id;
	let index: String = [
		("clean", change_time.as_str()),
		("gone", "0:0"),
		("changed", "0:0"),
	]
	.map(|(path, time)| record(&format!("H 100644 {id} 0\t{path}"), time))
	.concat();
	let status = format!("1 .M N... 100644 100644 100644 {id} {id} changed\0? untracked\0");
	let listing = listed_in(repository.root(), passed(&index), passed(&status)).unwrap();
	assert_eq!(listing.tree, tree_of(&[("clean", file("1"))]));
}

#[test]
fn untracked_file_that_disappears_is_not_listed() {
	assert_eq!(
		listed_in(Path::new("/nowhere"), passed(""), passed("? untracked\0")).unwrap(),
		WorktreeListing::default()
	);
}

#[test]
fn unexpected_listing_is_an_error() {
	let id = file("1").id;
	let good = format!("H 100644 {id} 0\ta");
	for index in [
		"garbage\0",
		&record("garbage", "0:0"),
		&record("H 100644 short 0\ta", "0:0"),
		&record(&format!("H 040000 {id} 0\ta"), "0:0"),
		&record(&format!("H 100644 {id}\ta"), "0:0"),
		&record(&format!("H 100644 {id} 0\t./"), "0:0"),
		&record(&good, "0"),
		&record(&good, "0:x"),
		&format!("{good}\0"),
		&format!("{good}\0  ctime: 0:0\n"),
		&record(&good, "0:0").replace("ctime", "time"),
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
	let nowhere = Path::new("/nowhere");
	for (index, status) in [
		(failed("fatal: broken"), passed("")),
		(passed(""), failed("fatal: broken")),
	] {
		let error = listed_in(nowhere, index, status).unwrap_err();
		assert!(error.ends_with("fatal: broken"), "{error}");
	}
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
	assert_eq!(listed("", "# stash 1\0").unwrap(), Tree::default());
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
