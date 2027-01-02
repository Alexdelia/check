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

#[test]
fn used_link_has_its_own_stamp_and_the_one_of_its_file() {
	for script in ["[ -L link ]", "[ -f link ]", "read -r line <link"] {
		let project = Project::with_supervisor();
		project.write("input", "good\n");
		project.link("input", "link");
		let [link, input] = ["link", "input"].map(|name| stamp_of(&project, name));
		let trace = project.trace(&["-c", script]);
		let path = project.path("link");
		assert_eq!(trace.first_own_map.get(&path), Some(&link), "{script}");
		assert_eq!(trace.first_seen_map.get(&path), Some(&input), "{script}");
	}
}

#[test]
fn link_moved_only_when_it_was_replaced() {
	let project = Project::with_supervisor();
	project.write("one/input", "good\n");
	project.link("one", "two");
	project.link("one/input", "link");
	let trace = project.trace(&["-c", "read -r line <link"]);
	assert_eq!(project.moved_list(&trace), Vec::<String>::new());
	project.link("two/input", "link");
	assert_eq!(project.moved_list(&trace), ["link"]);
}

#[test]
fn link_behind_a_linked_folder_moved_only_when_it_was_replaced() {
	let project = Project::with_supervisor();
	project.write("input", "good\n");
	project.write("folder/other", "good\n");
	project.link("../input", "folder/link");
	project.link("folder", "way");
	let trace = project.trace(&["-c", "[ -L way/link ]"]);
	assert_eq!(project.moved_list(&trace), Vec::<String>::new());
	fs::remove_file(project.path("folder/link")).unwrap();
	project.link("other", "folder/link");
	assert!(!project.moved_list(&trace).is_empty());
}

#[test]
fn file_that_became_a_link_to_itself_and_a_link_that_became_its_file_moved() {
	let project = Project::with_supervisor();
	project.write("file", "good\n");
	project.write("other", "good\n");
	project.link("other", "link");
	let trace = project.trace(&["-c", "read -r line <file; read -r line <link"]);
	assert_eq!(project.moved_list(&trace), Vec::<String>::new());
	fs::rename(project.path("file"), project.path("aside")).unwrap();
	project.link("aside", "file");
	fs::rename(project.path("other"), project.path("link")).unwrap();
	assert_eq!(project.moved_list(&trace), ["file", "link", "other"]);
}

#[test]
fn link_to_nothing_and_a_name_that_is_not_there_moved_only_when_they_changed() {
	let project = Project::with_supervisor();
	project.link("nothing", "link");
	let trace = project.trace(&["-c", "[ ! -e link ] && [ ! -e gone ]"]);
	assert_eq!(project.moved_list(&trace), Vec::<String>::new());
	project.link("nothing", "gone");
	project.remove("link");
	assert_eq!(project.moved_list(&trace), ["gone", "link"]);
}
