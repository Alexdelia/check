use std::path::Path;

use crate::Access;
use crate::test_support::Sandbox;

fn touched(sandbox: &Sandbox, input_list: &[(&str, Access)], path: &str) -> bool {
	sandbox
		.record_with_output(input_list, &["listed/output"])
		.touches(Path::new(path))
}

fn sandbox() -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("listed/output", "");
	sandbox.write("listed/known/a", "");
	sandbox.write("alone/a", "");
	sandbox
}

#[test]
fn every_input_is_touched_by_its_own_change() {
	let sandbox = sandbox();
	let input_list = [
		("alone/a", Access::Read),
		("listed", Access::List),
		("listed/known/a", Access::Stat),
		("none/b", Access::Absent),
	];
	for path in ["alone/a", "listed", "listed/known/a", "none/b"] {
		assert!(touched(&sandbox, &input_list, path), "{path}");
	}
	for path in ["alone/b", "other", "alone/a.rs", "listed/known/b"] {
		assert!(!touched(&sandbox, &input_list, path), "{path}");
	}
}

#[test]
fn entry_of_a_listed_folder_touches_unless_the_run_made_it() {
	let sandbox = sandbox();
	let input_list = [("listed", Access::List)];
	assert!(touched(&sandbox, &input_list, "listed/new"));
	assert!(!touched(&sandbox, &input_list, "listed/output"));
}

#[test]
fn file_in_a_new_folder_of_a_listed_folder_touches() {
	let sandbox = sandbox();
	assert!(touched(
		&sandbox,
		&[("listed", Access::List)],
		"listed/new/deep/a"
	));
	let known = [("listed", Access::List), ("listed/known", Access::Stat)];
	assert!(!touched(&sandbox, &known, "listed/known/new"));
}

#[test]
fn file_beneath_a_folder_that_was_looked_for_touches() {
	let sandbox = sandbox();
	assert!(touched(&sandbox, &[("none", Access::Absent)], "none/new"));
}

#[test]
fn path_that_became_a_file_or_a_link_above_an_input_touches() {
	let sandbox = sandbox();
	assert!(touched(&sandbox, &[("alone/a", Access::Read)], "alone"));
	assert!(!touched(&sandbox, &[("alone/a", Access::Read)], "alon"));
}
