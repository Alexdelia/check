use std::fs;
use std::os::unix::fs::symlink;
use std::sync::mpsc::{TryRecvError, channel};
use std::thread;

use lockfile::LockFile;

use crate::copy_folder::copy_folder;
use crate::test_support::{Repository, SnapshotDirectory};
use crate::{ObjectId, Snapshot};

fn first_commit(repository: &Repository) -> ObjectId {
	repository.write(".gitignore", "/target\n");
	repository.write("changed", "1");
	repository.write("folder/removed", "1");
	repository.write("folder/same", "1");
	repository.write("run", "1");
	repository.set_mode("run", 0o755);
	symlink("folder/same", repository.path("link")).unwrap();
	repository.commit_id("one")
}

fn change(repository: &Repository) {
	repository.write("changed", "2");
	repository.write("added", "2");
	fs::remove_file(repository.path("folder/removed")).unwrap();
	repository.commit("two");
}

#[test]
fn snapshot_holds_exactly_the_files() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	change(&repository);
	let second = repository.commit_id("three");
	let directory = SnapshotDirectory::new(&repository);
	for commit in [&first, &second, &first, &first] {
		directory.assert_holds(&repository, commit);
	}
	let snapshot = directory.open(&repository, &first);
	assert_eq!(snapshot.root(), copy_folder(directory.path()));
	assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 3);
}

#[test]
fn unchanged_files_keep_their_time_between_2_snapshots() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	change(&repository);
	let second = repository.commit_id("three");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &first));
	let name_list = [".gitignore", "folder/same", "link", "run"];
	let before = name_list.map(|name| directory.stamp(name));
	let changed_before = directory.stamp("changed");
	drop(directory.open(&repository, &second));
	assert_eq!(name_list.map(|name| directory.stamp(name)), before);
	assert_ne!(directory.stamp("changed"), changed_before);
}

#[test]
fn what_a_tool_did_is_undone_and_what_it_left_goes_away() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &first));
	let outside = repository.outside("outside");
	fs::create_dir_all(&outside).unwrap();
	fs::write(outside.join("same"), "outside").unwrap();
	fs::write(directory.file("changed"), "x").unwrap();
	fs::write(directory.file("run"), "longer").unwrap();
	fs::remove_file(directory.file("link")).unwrap();
	fs::remove_dir_all(directory.file("folder")).unwrap();
	symlink(&outside, directory.file("folder")).unwrap();
	fs::create_dir_all(directory.file("new/empty")).unwrap();
	fs::write(directory.file("new/file"), "x").unwrap();
	fs::create_dir_all(directory.file("target")).unwrap();
	fs::write(directory.file("target/object"), "warm").unwrap();
	repository.run(&[
		"init",
		"--quiet",
		directory.file("nested").to_str().unwrap(),
	]);
	directory.assert_holds(&repository, &first);
	assert!(!directory.file("new").exists());
	assert!(!directory.file("nested").exists());
	assert!(!directory.file("target").exists());
	assert_eq!(fs::read(outside.join("same")).unwrap(), b"outside");
}

#[test]
fn index_and_worktree_of_the_repository_are_never_touched() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	change(&repository);
	repository.write("changed", "in progress");
	repository.write("untracked", "1");
	let index = repository.path(".git/index");
	let index_before = fs::read(&index).unwrap();
	let tree_before = repository.worktree_tree();
	drop(SnapshotDirectory::new(&repository).open(&repository, &first));
	assert_eq!(fs::read(&index).unwrap(), index_before);
	assert_eq!(repository.worktree_tree(), tree_before);
	assert!(!repository.path(".git/index.lock").exists());
}

#[test]
fn lock_is_held_until_the_snapshot_is_dropped() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	let directory = SnapshotDirectory::new(&repository);
	let lock = directory.path().join("lock");
	let snapshot = directory.open(&repository, &first);
	assert!(LockFile::is_held(&lock).unwrap());
	let (completed, receiver) = channel();
	thread::scope(|scope| {
		let _waiting = scope.spawn(|| {
			drop(directory.open(&repository, &first));
			completed.send(()).unwrap();
		});
		assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
		drop(snapshot);
		receiver.recv().unwrap();
	});
	assert!(!LockFile::is_held(&lock).unwrap());
}

#[test]
fn unknown_tree_is_an_error_and_changes_nothing() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &first));
	fs::create_dir_all(directory.file("target")).unwrap();
	fs::write(directory.file("target/object"), "warm").unwrap();
	let unknown = ObjectId::parse("1".repeat(40).as_bytes()).unwrap();
	let git = repository.git();
	let error = Snapshot::open(&git, &unknown, directory.path()).unwrap_err();
	assert!(error.to_string().starts_with("`git ls-tree"), "{error}");
	assert!(directory.file("target/object").exists());
	directory.assert_holds(&repository, &first);
}

#[test]
fn unusable_directory_is_an_error_naming_it() {
	let repository = Repository::new();
	let first = first_commit(&repository);
	let git = repository.git();
	let error = Snapshot::open(&git, &first, &repository.path("changed")).unwrap_err();
	assert!(error.to_string().contains("changed/"), "{error}");
}
