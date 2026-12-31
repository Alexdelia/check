use std::fs;

use trace::Trace;
use tree::Stamp;

use crate::project::Project;

const REPLACED: &str = "read -r line <input; mv other input; read -r line <input";

fn stamp_of(project: &Project, name: &str) -> Stamp {
	Stamp::of(&fs::symlink_metadata(project.path(name)).unwrap())
}

fn first_stamp<'trace>(
	trace: &'trace Trace,
	project: &Project,
	name: &str,
) -> Option<&'trace Stamp> {
	trace.first_seen_map.get(&project.path(name))
}

#[test]
fn stamp_is_the_one_before_the_file_was_replaced() {
	let project = Project::with_supervisor();
	project.write("input", "old\n");
	project.write("other", "new\n");
	let old = stamp_of(&project, "input");
	let trace = project.trace(&["-c", REPLACED]);
	assert_eq!(first_stamp(&trace, &project, "input"), Some(&old));
	assert_ne!(stamp_of(&project, "input"), old);
}

#[test]
fn folder_that_was_listed_and_file_that_was_looked_at_have_a_stamp() {
	let project = Project::with_supervisor();
	project.write("folder/input", "good\n");
	let expected_list = ["folder", "folder/input"].map(|name| (name, stamp_of(&project, name)));
	let trace = project.trace(&["-c", "echo folder/*; [ -f folder/input ]"]);
	for (name, expected) in expected_list {
		assert_eq!(
			first_stamp(&trace, &project, name),
			Some(&expected),
			"{name}"
		);
	}
}

#[test]
fn file_made_by_the_command_has_no_stamp() {
	let project = Project::with_supervisor();
	let trace = project.trace(&["-c", "echo a >made; read -r line <made; [ ! -e gone ]"]);
	for name in ["made", "gone"] {
		assert_eq!(first_stamp(&trace, &project, name), None, "{name}");
	}
}
