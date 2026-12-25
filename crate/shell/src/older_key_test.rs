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
fn the_15_most_recently_used_older_keys_stay() {
	let sandbox = sandbox();
	add_environment(&sandbox, "new", 0);
	add_environment(&sandbox, "a", 1);
	add_environment(&sandbox, "b", 1);
	let busy_list: Vec<String> = (10_i32..24_i32)
		.map(|number| format!("used-{number}"))
		.collect();
	for key in &busy_list {
		add_environment(&sandbox, key, 5);
	}
	sandbox.add_profile("a");
	add_environment(&sandbox, "a", 2);
	sandbox.add_profile("b");
	fs::create_dir_all(sandbox.directory().join("b.tmp")).unwrap();
	remove_older_key(&sandbox.request("new"));
	let expected: Vec<String> = ["a.json", "a.profile", "a.profile-7-link", "new.json"]
		.map(String::from)
		.into_iter()
		.chain(busy_list.iter().map(|key| format!("{key}.json")))
		.collect();
	assert_eq!(sandbox.name_list(), expected);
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
