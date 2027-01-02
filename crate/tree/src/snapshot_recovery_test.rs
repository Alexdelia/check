use std::fs::{self, Permissions};

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::ObjectId;
use crate::copy_folder::copy_folder;
use crate::test_support::{Repository, SnapshotDirectory};

fn opened() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write(".gitignore", "*.generated\n");
	repository.write("folder/file", "1");
	repository.write("other", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	(repository, directory, commit)
}

#[test]
fn left_index_lock_is_removed() {
	let (repository, directory, commit) = opened();
	fs::write(directory.path().join("index.lock"), "partial").unwrap();
	fs::write(directory.file("other"), "partial").unwrap();
	directory.assert_holds(&repository, &commit);
}

#[test]
fn broken_index_is_rebuilt() {
	let (repository, directory, commit) = opened();
	for junk in [
		"",
		"junk",
		"DIRC and then junk that is long enough to be parsed",
	] {
		fs::write(directory.path().join("index"), junk).unwrap();
		fs::write(directory.file("folder/file"), "changed").unwrap();
		fs::write(directory.file("leftover"), "1").unwrap();
		directory.assert_holds(&repository, &commit);
	}
}

#[test]
fn file_tracked_by_the_lost_index_goes_away_even_when_ignored() {
	let (repository, directory, commit) = opened();
	repository.write("a.generated", "1");
	repository.run(&["add", "--force", "a.generated"]);
	let tracking = repository.commit_id("track");
	for lose in [
		|index: &Path| fs::write(index, "junk").unwrap(),
		|index: &Path| fs::remove_file(index).unwrap(),
	] {
		drop(directory.open(&repository, &tracking));
		assert!(directory.file("a.generated").exists());
		lose(&directory.path().join("index"));
		directory.assert_holds(&repository, &commit);
		assert!(!directory.file("a.generated").exists());
	}
}

#[test]
fn folder_locked_by_a_tool_never_blocks_the_next_open() {
	let (repository, directory, commit) = opened();
	for (path, mode) in [
		("locked/below", 0o555),
		("locked", 0o000),
		("folder", 0o555),
		("folder", 0o000),
	] {
		let folder = directory.file(path);
		fs::create_dir_all(&folder).unwrap();
		fs::write(folder.join("leftover"), "1").unwrap();
		fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
		directory.assert_holds(&repository, &commit);
		assert!(!directory.file("locked").exists());
	}
}

#[test]
fn missing_index_or_tree_is_rebuilt() {
	let (repository, directory, commit) = opened();
	fs::remove_file(directory.path().join("index")).unwrap();
	directory.assert_holds(&repository, &commit);
	fs::remove_dir_all(copy_folder(directory.path())).unwrap();
	directory.assert_holds(&repository, &commit);
}
