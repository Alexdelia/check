use capture::Captured;
use trace::{Access, Trace, Unseen};

use crate::project::Project;
use crate::rare_cut;

const MARK: &str = "begin of it";
const SOURCE: &str = include_str!("../fixture/tell.c");

fn after_the_mark_of(project: &Project, way: &str) -> Trace {
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_marked(journal, MARK.as_bytes()),
		&project.path("rare-cut"),
		&[way],
	);
	assert!(captured.passed(), "{way}: {captured:?}");
	report.after_mark.unwrap()
}

fn marked(mark: &str, script: &str) -> (Project, Captured, Option<Trace>) {
	let project = Project::with_supervisor();
	project.write("a", "a\n");
	project.write("b", "a\n");
	project.write("tell.c", SOURCE);
	assert!(project.passes("cc -o tell tell.c"));
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_marked(journal, mark.as_bytes()),
		project.shell(),
		&["-c", script],
	);
	assert_eq!(report.changed_list, []);
	assert_eq!(report.part_list.len(), 0);
	let whole = project.watched_trace();
	for name in ["a", "b"] {
		assert_eq!(
			whole.access_map.get(&project.path(name)),
			Some(&Access::Read),
			"{script}"
		);
	}
	(project, captured, report.after_mark)
}

fn read_after(mark: &str, script: &str) -> Option<Vec<&'static str>> {
	let (project, captured, after_mark) = marked(mark, script);
	assert!(captured.passed(), "{script}: {captured:?}");
	let trace = after_mark?;
	assert_eq!(trace.unseen_list, []);
	Some(
		["a", "b"]
			.into_iter()
			.filter(|name| trace.access_map.contains_key(&project.path(name)))
			.collect(),
	)
}

#[test]
fn only_what_follows_the_mark_is_kept() {
	for (script, expected) in [
		("cat a; ./tell 'begin of it'; cat b", Some(vec!["b"])),
		("cat a b; ./tell 'begin of it all'", Some(vec![])),
		(
			"cat a; (: && ./tell 'begin of it'); cat a b",
			Some(vec!["a", "b"]),
		),
		(
			"cat a; ./tell 'begin of it'; cat b; ./tell 'begin of it'",
			Some(vec!["b"]),
		),
		("cat a; ./tell 'begin ' 'of it'; cat b", None),
		("cat a; ./tell ' begin of it'; cat b", None),
		("cat a; echo 'begin of it'; cat b", None),
		("cat a; ./tell 'begin of'; cat b", None),
		("cat a b", None),
	] {
		assert_eq!(read_after(MARK, script), expected, "{script}");
	}
}

#[test]
fn empty_mark_never_comes() {
	assert_eq!(read_after("", "cat a; ./tell 'begin of it'; cat b"), None);
}

#[test]
fn text_of_a_marked_command_comes_through_whole() {
	let script =
		"cat a b >/dev/null; for one in {1..30}; do ./tell 'begin of it' \"$one\" '\n'; done";
	let (_, captured, after_mark) = marked(MARK, script);
	assert!(after_mark.is_some());
	assert_eq!(captured.error_text().lines().count(), 30);
}

#[test]
fn file_written_before_the_mark_is_read_as_an_input_after_it() {
	let script = "cat a b; echo c >c; ./tell 'begin of it'; cat c; echo d >d";
	let (project, captured, after_mark) = marked(MARK, script);
	assert!(captured.passed(), "{captured:?}");
	let trace = after_mark.unwrap();
	assert_eq!(
		trace.access_map.get(&project.path("c")),
		Some(&Access::Read)
	);
	assert!(trace.written_set.contains(&project.path("d")));
}

#[test]
fn view_that_changed_before_the_mark_is_told_after_it() {
	let project = rare_cut::project();
	if !project.passes("unshare -Urm true") {
		return;
	}
	let trace = after_the_mark_of(&project, "mount");
	assert!(matches!(
		trace.unseen_list.as_slice(),
		[Unseen::NotFollowed(_)]
	));
}

#[test]
fn repeated_look_that_is_under_way_at_the_mark_counts_after_it() {
	let project = rare_cut::project();
	let trace = after_the_mark_of(&project, "twice");
	assert_eq!(
		trace.access_map.get(&project.path("waiting")),
		Some(&Access::Read)
	);
}

#[test]
fn link_made_before_the_mark_is_an_input_after_it() {
	let script = "cat a b; ln -s \"$PWD\" link; ./tell 'begin of it'; [ -e link/missing ] || :";
	let (project, captured, after_mark) = marked(MARK, script);
	assert!(captured.passed(), "{captured:?}");
	let trace = after_mark.unwrap();
	for (name, expected) in [("missing", Access::Absent), ("link", Access::Stat)] {
		assert_eq!(
			trace.access_map.get(&project.path(name)),
			Some(&expected),
			"{name}"
		);
	}
}
