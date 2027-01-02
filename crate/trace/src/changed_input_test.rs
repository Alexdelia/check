use std::path::{Path, PathBuf};

use crate::test_support::Sandbox;
use crate::{Access, Place, Role, Trace, changed_input};

fn changed(sandbox: &Sandbox, name: &str) -> bool {
	changed_after(sandbox, name, None)
}

fn changed_after(sandbox: &Sandbox, name: &str, access: Option<Access>) -> bool {
	let trace = Trace {
		access_map: access
			.map(|known| (sandbox.path(name), known))
			.into_iter()
			.collect(),
		modified_set: [sandbox.path(name)].into(),
		..Trace::default()
	};
	sandbox
		.with_place(|place| changed_input(&trace, place))
		.is_some()
}

#[test]
fn input_the_run_changed_is_named_unless_it_is_state_of_a_tool() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.set_role("cache", Role::OwnWriteNever(PathBuf::from("cache")));
	assert!(changed(&sandbox, "a"));
	assert!(!changed(&sandbox, "cache"));
	assert!(!changed(&sandbox, "target/a"));
}

#[test]
fn measurement_of_coverage_counts_only_when_it_was_read_before() {
	let sandbox = Sandbox::new();
	for name in [".coverage", "d/.coverage", ".coverage.host.1"] {
		for access in [None, Some(Access::Stat)] {
			assert!(!changed_after(&sandbox, name, access), "{name} {access:?}");
		}
		assert!(changed_after(&sandbox, name, Some(Access::Read)), "{name}");
	}
	for name in [".coveragerc", "coverage"] {
		assert!(changed_after(&sandbox, name, None), "{name}");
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
			)
		})
	};
	assert_eq!(changed_of(&["d/a", "d/b"]), Some(sandbox.path("d")));
	assert_eq!(changed_of(&["d/a", "e/b"]), Some(sandbox.path("d/a")));
}
