use std::path::{Path, PathBuf};

use crate::test_support::Sandbox;
use crate::{Access, Place, Role, Trace, changed_input};

fn changed(sandbox: &Sandbox, name: &str) -> bool {
	let trace = Trace {
		modified_set: [sandbox.path(name)].into(),
		..Trace::default()
	};
	sandbox
		.with_place(|place| changed_input(&trace, place, &|_| false))
		.is_some()
}

#[test]
fn input_the_run_changed_is_named_unless_it_is_state_of_a_tool() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.set_role("cache", Role::OwnWriteNever(PathBuf::from("cache")));
	assert!(changed(&sandbox, "a"));
	assert!(!changed(&sandbox, "cache"));
	sandbox.set_role("env", Role::OwnWriteLeft(PathBuf::from("env")));
	assert!(!changed(&sandbox, "env"));
	assert!(!changed(&sandbox, "target/a"));
}

#[test]
fn file_overwritten_before_it_was_read_is_no_changed_input() {
	let sandbox = Sandbox::new();
	sandbox.write("report", "1");
	sandbox.folder("folder");
	let changed = |name: &str, is_tracked: bool| {
		let trace = Trace {
			access_map: [(sandbox.path(name), Access::Stat)].into(),
			modified_set: [sandbox.path(name)].into(),
			overwritten_set: [sandbox.path(name)].into(),
			..Trace::default()
		};
		sandbox.with_place(|place| changed_input(&trace, place, &|_| is_tracked))
	};
	assert_eq!(changed("report", false), None);
	assert_eq!(changed("report", true), Some(sandbox.path("report")));
	for name in ["gone", "folder"] {
		assert_eq!(changed(name, false), Some(sandbox.path(name)), "{name}");
	}
}

#[test]
fn folder_is_named_when_more_than_1_file_of_it_was_changed() {
	let sandbox = Sandbox::new();
	let changed_of = |name_list: &[&str]| {
		let trace = Trace {
			modified_set: name_list.iter().map(|name| sandbox.path(name)).collect(),
			..Trace::default()
		};
		let environment = |path: &Path, _| Role::Environment(path.to_path_buf());
		sandbox.with_place(|place| {
			changed_input(
				&trace,
				&Place {
					role: &environment,
					..*place
				},
				&|_| false,
			)
		})
	};
	assert_eq!(changed_of(&["d/a", "d/b"]), Some(sandbox.path("d")));
	assert_eq!(changed_of(&["d/a", "e/b"]), Some(sandbox.path("d/a")));
}
