use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::thread;

use crate::directory_lock::directory_lock;
use crate::test_support::{HookSandbox, PROGRAM};
use crate::{HookAction, HookEvent};

const FOREIGN: &str = "#!/bin/sh\necho mine\n";

#[test]
fn lock_is_exclusive_until_dropped() {
	let sandbox = HookSandbox::new();
	let other = File::open(sandbox.directory().path()).unwrap();
	let lock = directory_lock(sandbox.directory().path()).unwrap();
	assert!(other.try_lock().is_err());
	drop(lock);
	other.try_lock().unwrap();
}

#[test]
fn missing_directory_has_no_lock() {
	let sandbox = HookSandbox::without_directory();
	assert!(directory_lock(sandbox.directory().path()).is_none());
}

#[test]
fn installs_at_once_keep_a_foreign_hook_aside_once() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-push", FOREIGN, 0o755);
	let action_list = thread::scope(|scope| {
		[(); 4]
			.map(|()| scope.spawn(|| sandbox.install_action(HookEvent::PrePush)))
			.map(|worker| worker.join().unwrap())
	});
	let count = |wanted: HookAction| {
		action_list
			.iter()
			.filter(|action| **action == wanted)
			.count()
	};
	assert_eq!(count(HookAction::KeptAside), 1, "{action_list:?}");
	assert_eq!(count(HookAction::Kept), 3, "{action_list:?}");
	assert_eq!(sandbox.content("pre-push.legacy"), FOREIGN);
}

fn is_waited_for(directory: &Path) -> bool {
	let inode = format!(":{inode} ", inode = fs::metadata(directory).unwrap().ino());
	fs::read_to_string("/proc/locks")
		.unwrap()
		.lines()
		.any(|line| line.contains("-> FLOCK") && line.contains(&inode))
}

#[test]
fn uninstall_waits_for_the_lock_before_it_reads_or_removes() {
	let sandbox = HookSandbox::new();
	drop(
		sandbox
			.directory()
			.install(Path::new(PROGRAM), None)
			.unwrap(),
	);
	let lock = directory_lock(sandbox.directory().path()).unwrap();
	let change_list = thread::scope(|scope| {
		let worker = scope.spawn(|| sandbox.directory().uninstall().unwrap());
		while !is_waited_for(sandbox.directory().path()) {
			assert!(!worker.is_finished(), "uninstall ignored the lock");
			thread::yield_now();
		}
		assert_eq!(sandbox.name_list().len(), 4);
		sandbox.write("pre-push", FOREIGN, 0o755);
		drop(lock);
		worker.join().unwrap()
	});
	assert_eq!(change_list.len(), 3);
	assert_eq!(sandbox.name_list(), ["pre-push"]);
}
