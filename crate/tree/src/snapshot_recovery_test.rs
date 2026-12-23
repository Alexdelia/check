use std::fs::{self, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use capture::{Call, Capture, Captured};

use crate::test_support::{IsolatedCapture, Repository, SnapshotDirectory};
use crate::{Git, ObjectId, Snapshot};

#[derive(Debug)]
struct KilledAtClean<'capture> {
	capture: &'capture IsolatedCapture,
}

impl Capture for KilledAtClean<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call.argv().iter().any(|argument| *argument == "clean") {
			return Err(io::Error::from(ErrorKind::Interrupted));
		}
		self.capture.run(call)
	}
}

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
	let filled = fs::read(directory.path().join("lock")).unwrap();
	assert_eq!(filled, b"");
}

#[test]
fn interrupted_filling_recovers_from_a_locked_folder() {
	let (repository, directory, commit) = opened();
	let folder = directory.file("locked");
	fs::create_dir_all(&folder).unwrap();
	fs::write(folder.join("leftover"), "1").unwrap();
	fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();
	fs::write(directory.path().join("lock"), "filling").unwrap();
	directory.assert_holds(&repository, &commit);
}

#[test]
fn missing_index_or_tree_is_rebuilt() {
	let (repository, directory, commit) = opened();
	fs::remove_file(directory.path().join("index")).unwrap();
	directory.assert_holds(&repository, &commit);
	fs::remove_dir_all(directory.path().join("tree")).unwrap();
	directory.assert_holds(&repository, &commit);
}

#[test]
fn interrupted_filling_leaves_nothing_even_ignored() {
	let (repository, directory, commit) = opened();
	let killed = KilledAtClean {
		capture: repository.capture(),
	};
	let git = Git::discover(&killed, repository.root()).unwrap().unwrap();
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap_err());
	fs::write(directory.file("tracked-elsewhere.generated"), "1").unwrap();
	directory.assert_holds(&repository, &commit);
	assert!(!directory.file("tracked-elsewhere.generated").exists());
	fs::write(directory.file("ordinary.generated"), "1").unwrap();
	directory.assert_holds(&repository, &commit);
	assert!(directory.file("ordinary.generated").exists());
}
