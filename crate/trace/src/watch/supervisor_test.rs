use std::ffi::OsString;
use std::fs;

use launcher::Reason;
use tempfile::TempDir;

use crate::watch::journal::Journal;
use crate::watch::supervised::Supervised;
use crate::watch::supervisor::Supervisor;
use crate::watch::watcher::KEPT_FILE_COUNT;

fn assert_never_came(mut supervised: Supervised) {
	assert_ne!(supervised.word_list(), Vec::<OsString>::new());
	assert_eq!(supervised.left_after_the_command(), Vec::<u32>::new());
	let report = supervised.report();
	assert_eq!(report.trace, Err(Reason::Gone));
	assert_eq!(report.changed_list, []);
	assert!(report.not_started.is_none());
}

#[test]
fn command_that_never_came_is_not_waited_for() {
	let folder = TempDir::new().unwrap();
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT).unwrap();
	let first = supervisor.expect(&Journal::default());
	let second = supervisor.expect(&Journal::default());
	assert_ne!(first.word_list(), second.word_list());
	assert_never_came(second);
	assert_never_came(first);
}

#[test]
fn command_of_a_supervisor_that_is_gone_is_not_waited_for() {
	let folder = TempDir::new().unwrap();
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT).unwrap();
	let supervised = supervisor.expect(&Journal::default());
	drop(supervisor);
	assert_never_came(supervised);
}

#[test]
fn folder_that_is_not_there_is_an_error() {
	let folder = TempDir::new().unwrap();
	fs::create_dir_all(folder.path().join("there")).unwrap();
	drop(Supervisor::open(&folder.path().join("there"), KEPT_FILE_COUNT).unwrap());
	drop(Supervisor::open(&folder.path().join("gone"), KEPT_FILE_COUNT).unwrap_err());
}
