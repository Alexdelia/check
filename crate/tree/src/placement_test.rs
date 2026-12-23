use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::test_support::{Repository, SnapshotDirectory};
use crate::{ObjectId, Snapshot};

fn assert_refused(snapshot: &Snapshot, path: &str, reason: &str) {
	let error = snapshot.place(Path::new(path), b"placed").unwrap_err();
	assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
	assert_eq!(error.to_string(), format!("`{path}` {reason}"));
}

fn with_ignored() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write(".gitignore", ".env\nlocal\n");
	repository.write("folder/file", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	(repository, directory, commit)
}

#[test]
fn placed_file_is_there_until_the_next_open() {
	let (repository, directory, commit) = with_ignored();
	let snapshot = directory.open(&repository, &commit);
	let path_list = [".env", "folder/.env", "./local/deep/file"];
	for path in path_list {
		snapshot.place(Path::new(path), b"first").unwrap();
		snapshot.place(Path::new(path), b"\xff 2").unwrap();
		assert_eq!(fs::read(directory.file(path)).unwrap(), b"\xff 2");
	}
	assert_eq!(
		directory.answer(&repository, &["status", "--porcelain"]),
		""
	);
	drop(snapshot);
	directory.assert_holds(&repository, &commit);
	for path in path_list {
		assert!(!directory.file(path).exists(), "{path}");
	}
	assert!(!directory.file("local").exists());
}

#[test]
fn path_that_leaves_the_root_is_refused() {
	let (repository, directory, commit) = with_ignored();
	let snapshot = directory.open(&repository, &commit);
	let outside = repository.outside("outside");
	let absolute = outside.join("file");
	for path in [
		"",
		".",
		"../file",
		"local/../../file",
		"folder/..",
		absolute.to_str().unwrap(),
		".git/config",
		"local/.git/config",
	] {
		assert_refused(&snapshot, path, "is not a path below the snapshot");
	}
	assert!(!directory.path().join("file").exists());
	assert!(!directory.file("local").exists());
}

#[test]
fn path_through_a_symlink_is_refused() {
	let (repository, directory, _) = with_ignored();
	let outside = repository.outside("outside");
	fs::create_dir_all(&outside).unwrap();
	symlink(&outside, repository.path("link")).unwrap();
	symlink(outside.join("new"), repository.path("dangling")).unwrap();
	let commit = repository.commit_id("link");
	let snapshot = directory.open(&repository, &commit);
	symlink(outside.join("new"), directory.file("local")).unwrap();
	for path in ["link/file", "link/deep/file", "dangling/file", "local"] {
		assert_refused(&snapshot, path, "goes through a symlink");
	}
	assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn file_of_the_tree_is_never_replaced() {
	let (repository, directory, commit) = with_ignored();
	let snapshot = directory.open(&repository, &commit);
	assert_refused(&snapshot, "folder/file", "is a file of the tree");
	let error = snapshot
		.place(Path::new("folder/file/below"), b"1")
		.unwrap_err();
	assert_eq!(error.kind(), ErrorKind::NotADirectory);
	assert_eq!(fs::read(directory.file("folder/file")).unwrap(), b"1");
}
