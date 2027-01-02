use trace::{Cut, Part};

use crate::part_sum::assert_sum;
use crate::project::Project;

const SOURCE: &str = include_str!("../fixture/own_link.c");
const TELL: &str = include_str!("../fixture/tell.c");

fn divided(project: &Project, script: &str) -> Vec<Part> {
	let cut = Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", script],
	);
	assert!(captured.passed(), "{script}: {captured:?}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("document"),
	);
	report.part_list
}

fn project() -> Project {
	let project = Project::with_supervisor();
	for name in ["data/keep", "document/keep", "other/there"] {
		project.write(name, "a\n");
	}
	project
}

#[test]
fn name_that_must_be_free_behind_an_own_link_is_an_input() {
	let project = project();
	project.write("own_link.c", SOURCE);
	assert!(project.passes("cc -o own-link own_link.c"));
	for way in ["symlink", "mkdir", "hard"] {
		let part_list = divided(&project, &format!("exec ./own-link {way}"));
		let [part] = part_list.as_slice() else {
			panic!("{part_list:?}")
		};
		let recorded = project.recorded(&part.trace);
		assert_eq!(project.difference(&recorded), None, "{way}");
		project.write("other/new", "a\n");
		assert!(project.difference(&recorded).is_some(), "{way}");
		project.remove("other/new");
	}
	drop(divided(&project, "exec ./own-link rename"));
}

#[test]
fn file_removed_behind_an_own_link_is_written() {
	for script in [
		"ln -s \"$PWD/other\" link; rm link/there; rm link",
		"(ln -s \"$PWD/other\" link); echo >document/$$.json; rm link/there; rm link",
	] {
		let project = project();
		let part_list = divided(&project, script);
		let path = project.path("other/there");
		let last = part_list.last().unwrap();
		assert!(last.trace.written_set.contains(&path), "{script}");
	}
}

#[test]
fn file_removed_behind_an_own_link_after_a_mark_is_written() {
	let project = project();
	project.write("tell.c", TELL);
	assert!(project.passes("cc -o tell tell.c"));
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_marked(journal, b"begin of it"),
		project.shell(),
		&[
			"-c",
			"ln -s \"$PWD/other\" link; ./tell 'begin of it'; rm link/there",
		],
	);
	assert!(captured.passed(), "{captured:?}");
	let after = report.after_mark.unwrap();
	assert!(after.written_set.contains(&project.path("other/there")));
}

#[test]
fn link_made_behind_an_own_link_is_followed() {
	let project = project();
	let script = "ln -s \"$PWD/other\" link; ln -s \"$PWD/data\" link/in; [ -e link/in/missing ] || rm link/in link";
	let part_list = divided(&project, script);
	let whole = project.recorded(&part_list[0].trace);
	assert_eq!(project.difference(&whole), None);
	project.write("data/missing", "a\n");
	assert!(project.difference(&whole).is_some());
}

#[test]
fn path_above_an_own_link_has_the_same_name_in_every_part() {
	let project = project();
	project.write("c", "a\n");
	let script = "ln -s data link; : <link/../c; echo >document/$$.json; rm -f link/../c; rm link";
	let part_list = divided(&project, script);
	let path = project.path("c");
	assert_eq!(part_list[0].access(&path), Some(trace::Access::Read));
	let is_written = |part: &Part| part.trace.written_set.contains(&path);
	assert!(part_list[1..].iter().any(is_written), "{part_list:?}");
}
