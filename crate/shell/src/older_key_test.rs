use std::fs::{self, File};
use std::time::{Duration, SystemTime};

use lockfile::LockFile;

use crate::older_key::remove_older_key;
use crate::test_support::ShellSandbox;

fn sandbox() -> ShellSandbox {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.directory()).unwrap();
	sandbox
}

fn add_environment(sandbox: &ShellSandbox, key: &str, second: u64) {
	let written = SystemTime::UNIX_EPOCH
		.checked_add(Duration::from_secs(second))
		.unwrap();
	let file = File::create(sandbox.directory().join(format!("{key}.json"))).unwrap();
	file.set_modified(written).unwrap();
}

#[test]
fn the_4_most_recent_older_keys_stay() {
	let sandbox = sandbox();
	for (key, second) in [("new", 0), ("a", 5), ("b", 1), ("c", 4), ("d", 2), ("e", 3)] {
		add_environment(&sandbox, key, second);
	}
	sandbox.add_profile("a");
	sandbox.add_profile("b");
	fs::create_dir_all(sandbox.directory().join("b.tmp")).unwrap();
	remove_older_key(&sandbox.request("new"));
	assert_eq!(
		sandbox.name_list(),
		[
			"a.json",
			"a.profile",
			"a.profile-7-link",
			"c.json",
			"d.json",
			"e.json",
			"new.json"
		]
	);
}

#[test]
fn key_that_never_finished_is_removed_unless_in_use() {
	let sandbox = sandbox();
	for key in ["busy", "dead"] {
		sandbox.add_profile(key);
		drop(File::create(sandbox.directory().join(format!("{key}.lock"))).unwrap());
	}
	let busy = LockFile::exclusive(&sandbox.directory().join("busy.lock")).unwrap();
	remove_older_key(&sandbox.request("new"));
	drop(busy);
	assert_eq!(
		sandbox.name_list(),
		["busy.lock", "busy.profile", "busy.profile-7-link"]
	);
}
