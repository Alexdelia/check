use std::collections::BTreeMap;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};

use capture::{Call, Capture, Captured};

use crate::test_support::{IsolatedCapture, Repository, SnapshotDirectory, folder_content};
use crate::{Git, ObjectId, Snapshot};

#[derive(Debug)]
struct KilledAt<'capture> {
	capture: &'capture IsolatedCapture,
	command: &'static str,
}

impl Capture for KilledAt<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call.argv().iter().any(|argument| *argument == self.command) {
			resume_unwind(Box::new("killed"));
		}
		self.capture.run(call)
	}
}

fn assert_rebuilt(repository: &Repository, directory: &SnapshotDirectory, commit: &ObjectId) {
	directory.assert_holds(repository, commit);
	assert_eq!(
		directory.answer(repository, &["status", "--porcelain", "--ignored"]),
		""
	);
	assert_eq!(directory.answer(repository, &["show", "HEAD:other"]), "1");
	assert_eq!(
		state_of(directory),
		state_of(&first_snapshot(repository, commit))
	);
}

fn first_snapshot(repository: &Repository, commit: &ObjectId) -> SnapshotDirectory {
	let fresh = SnapshotDirectory::named(repository, "fresh");
	drop(fs::remove_dir_all(fresh.path()));
	drop(fresh.open(repository, commit));
	fresh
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

fn state_of(directory: &SnapshotDirectory) -> BTreeMap<PathBuf, Vec<u8>> {
	let mut content_map = folder_content(&directory.file(".git"));
	assert!(content_map.remove(Path::new("index")).is_some());
	content_map
}

#[test]
fn broken_repository_is_made_again() {
	let (repository, directory, commit) = opened();
	for damage in [
		|git: &Path| fs::remove_dir_all(git).unwrap(),
		|git: &Path| fs::remove_file(git.join("HEAD")).unwrap(),
		|git: &Path| fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap(),
		|git: &Path| fs::write(git.join("config"), "junk").unwrap(),
		|git: &Path| fs::write(git.join("index"), "junk").unwrap(),
		|git: &Path| fs::write(git.join("index.lock"), "junk").unwrap(),
		|git: &Path| fs::create_dir_all(git.join("hooks")).unwrap(),
		|git: &Path| fs::write(git.join("refs/heads/tool"), "junk").unwrap(),
		|git: &Path| fs::remove_dir_all(git.join("refs")).unwrap(),
		|git: &Path| fs::remove_file(git.join("objects/info/alternates")).unwrap(),
		|git: &Path| fs::write(git.join("packed-refs"), "junk").unwrap(),
		|git: &Path| fs::create_dir_all(git.join("objects/aa/b")).unwrap(),
		|git: &Path| fs::write(git.join("shallow"), "junk").unwrap(),
		|git: &Path| {
			fs::set_permissions(git.join("config"), Permissions::from_mode(0o644)).unwrap();
		},
	] {
		damage(&directory.file(".git"));
		assert_rebuilt(&repository, &directory, &commit);
	}
}

#[test]
fn foreign_repository_is_replaced_and_never_touched() {
	let (repository, directory, commit) = opened();
	let foreign = Repository::new();
	foreign.write("file", "1");
	foreign.commit("one");
	let before = foreign.git_folder_content();
	let own = directory.file(".git");
	fs::remove_dir_all(&own).unwrap();
	symlink(foreign.path(".git"), &own).unwrap();
	assert_rebuilt(&repository, &directory, &commit);
	fs::remove_dir_all(&own).unwrap();
	let pointer = format!("gitdir: {place}\n", place = foreign.path(".git").display());
	fs::write(&own, pointer).unwrap();
	assert_rebuilt(&repository, &directory, &commit);
	assert_eq!(foreign.git_folder_content(), before);
}

#[test]
fn commit_and_branch_of_a_tool_are_forgotten() {
	let (repository, directory, commit) = opened();
	directory.run(&repository, &["switch", "--quiet", "--create", "tool"]);
	fs::write(directory.file("other"), "2").unwrap();
	directory.run(
		&repository,
		&["commit", "--quiet", "--all", "--message", "tool"],
	);
	assert_rebuilt(&repository, &directory, &commit);
}

#[test]
fn process_killed_at_any_step_leaves_a_usable_directory() {
	let (repository, directory, first) = opened();
	repository.write(".gitattributes", "*.txt text\n");
	repository.write("a.generated", "1");
	repository.run(&["add", "--force", "a.generated"]);
	let second = repository.commit_id("two");
	for command in [
		"diff-index",
		"read-tree",
		"checkout-index",
		"clean",
		"config",
		"for-each-ref",
	] {
		let killed = KilledAt {
			capture: repository.capture(),
			command,
		};
		let git = Git::discover(&killed, repository.root()).unwrap().unwrap();
		let tree = git.tree_id(&second).unwrap();
		let opening = AssertUnwindSafe(|| Snapshot::open(&git, &tree, Some(&second), directory.path()));
		drop(catch_unwind(opening).unwrap_err());
		assert_rebuilt(&repository, &directory, &first);
	}
}
