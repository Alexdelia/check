use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use tree::Stamp;

use crate::file_system::FileSystem;
use crate::test_support::Sandbox;
use crate::{Role, StampTable, Trace, changed_input};

fn changed(sandbox: &Sandbox, name: &str, seen: Option<Stamp>, table: &StampTable) -> bool {
	let path = sandbox.path(name);
	let trace = Trace {
		modified_set: [path.clone()].into(),
		..Trace::default()
	};
	let first_seen_map: BTreeMap<PathBuf, Stamp> =
		seen.map(|stamp| (path, stamp)).into_iter().collect();
	sandbox
		.with_place(|place| changed_input(&trace, &first_seen_map, place, table))
		.is_some()
}

#[test]
fn input_the_run_changed_is_named_unless_it_is_state_of_a_tool() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.set_role("cache", Role::OwnWriteNever(PathBuf::from("cache")));
	let table = StampTable::default();
	assert!(changed(&sandbox, "a", None, &table));
	assert!(!changed(&sandbox, "cache", None, &table));
	assert!(!changed(&sandbox, "target/a", None, &table));
}

#[test]
fn same_bytes_written_again_change_nothing_when_they_were_known() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let path = sandbox.path("a");
	let metadata = fs::metadata(&path).unwrap();
	let seen = Some(Stamp::of(&metadata));
	let later = metadata
		.modified()
		.unwrap()
		.checked_add(Duration::from_hours(1))
		.unwrap();
	let open = || StampTable::open_with(sandbox.path("../table"), later, |_| FileSystem::OnDisk);
	let first = open();
	drop(first.content(&path, &metadata).unwrap());
	first.keep().unwrap();
	let table = open();

	sandbox.write("a", "1");
	assert!(!changed(&sandbox, "a", seen, &table));
	assert!(changed(&sandbox, "a", None, &table));
	assert!(changed(&sandbox, "a", seen, &StampTable::default()));
	sandbox.mode("a", 0o755);
	assert!(changed(&sandbox, "a", seen, &table));
	sandbox.mode("a", 0o644);
	sandbox.write("a", "2");
	assert!(changed(&sandbox, "a", seen, &table));
	sandbox.remove("a");
	assert!(changed(&sandbox, "a", seen, &table));
}
