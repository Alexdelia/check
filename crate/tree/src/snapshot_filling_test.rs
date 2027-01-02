use std::fs::{self, File, Permissions};
use std::io;
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use capture::{Call, Capture, Captured};

use crate::copy_folder::copy_folder;
use crate::test_support::{IsolatedCapture, Repository, SnapshotDirectory};
use crate::{Git, ObjectId, Snapshot};

#[derive(Debug)]
struct OrphanAtWork<'capture> {
	capture: &'capture IsolatedCapture,
	index: PathBuf,
	work_folder: PathBuf,
}

impl Capture for OrphanAtWork<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call.argv().contains(&"init".as_ref()) {
			let _: Option<()> = fs::write(self.work_folder.join("late"), "orphan").ok();
			let _: Option<()> = fs::rename(self.index.with_extension("lock"), &self.index).ok();
		}
		self.capture.run(call)
	}
}

fn opened() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.write("folder/file", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	(repository, directory, commit)
}

#[test]
fn git_left_behind_by_a_killed_process_never_writes_in_the_next_snapshot() {
	let (repository, directory, commit) = opened();
	let left = directory.path().join("filling/left");
	fs::create_dir_all(&left).unwrap();
	fs::rename(directory.path().join("index"), left.join("index")).unwrap();
	fs::write(left.join("index.lock"), "partial").unwrap();
	let folder_of_the_orphan = File::open(copy_folder(directory.path())).unwrap();
	let orphan = OrphanAtWork {
		capture: repository.capture(),
		index: left.join("index"),
		work_folder: format!(
			"/proc/self/fd/{descriptor}",
			descriptor = folder_of_the_orphan.as_raw_fd()
		)
		.into(),
	};
	let git = Git::discover(&orphan, repository.root()).unwrap().unwrap();
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap());
	assert_eq!(directory.tree(), git.commit_tree(&commit).unwrap());
	directory.assert_holds(&repository, &commit);
}

#[test]
fn nothing_but_the_layout_stays_after_an_interruption() {
	let (repository, directory, commit) = opened();
	fs::remove_file(directory.path().join("index")).unwrap();
	fs::write(directory.file("folder/leftover"), "1").unwrap();
	fs::set_permissions(directory.file("folder"), Permissions::from_mode(0o555)).unwrap();
	fs::set_permissions(directory.file(""), Permissions::from_mode(0o555)).unwrap();
	directory.assert_holds(&repository, &commit);
	directory.assert_holds(&repository, &commit);
	let mut name_list: Vec<_> = fs::read_dir(directory.path())
		.unwrap()
		.map(|entry| entry.unwrap().file_name())
		.collect();
	name_list.sort();
	assert_eq!(name_list, ["index", "lock", "up"]);
}
