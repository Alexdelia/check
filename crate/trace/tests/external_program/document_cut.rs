use std::path::{Path, PathBuf};

use capture::Captured;
use trace::{Access, Cut, Journal, Part, Supervisor, Unseen};

use crate::part_sum::assert_sum;
use crate::project::Project;

const BLOCKED_OPEN: &str = include_str!("../fixture/blocked_open.c");
const HALF_LIST: &str = include_str!("../fixture/half_list.c");
const HAND_OVER: &str = include_str!("../fixture/hand_over.c");
const READS: &str =
	"look() { read -r line <\"$1\"; }; cut() { echo >\"document/$BASHPID.json\"; }; ";

fn cut(project: &Project) -> Cut {
	Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	}
}

fn divided(project: &Project, script: &str) -> (Captured, Vec<Part>) {
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut(project)),
		project.shell(),
		&["-c", &[READS, script].concat()],
	);
	assert_eq!(report.after_mark, None);
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("document"),
	);
	(captured, report.part_list)
}

fn part_count_of(project: &Project, script: &str) -> usize {
	let (captured, part_list) = divided(project, script);
	assert!(captured.passed(), "{script}: {captured:?}");
	part_list.len()
}

fn project() -> Project {
	let project = Project::with_supervisor();
	for name in ["a", "b", "document/keep", "document-more/keep"] {
		project.write(name, "a\n");
	}
	project
}

fn read_list(project: &Project, part: &Part) -> Vec<String> {
	["a", "b", "document"]
		.into_iter()
		.filter(|name| part.access(&project.path(name)) == Some(Access::Read))
		.map(str::to_owned)
		.collect()
}

#[test]
fn document_belongs_to_neither_side() {
	let project = project();
	let (captured, part_list) = divided(&project, "look a; cut; look b");
	assert!(captured.passed(), "{captured:?}");
	let [first, last] = part_list.as_slice() else {
		panic!("{part_list:?}")
	};
	assert_eq!((first.number, last.number), (0, 1));
	assert_eq!(first.process, last.process);
	assert_eq!(first.directory, project.path(""));
	assert_eq!(first.argument_list[1], "-c");
	assert_eq!(read_list(&project, first), ["a"]);
	assert_eq!(read_list(&project, last), ["b"]);
	for part in &part_list {
		assert!(part.is_complete());
		assert!(part.trace.written_set.is_empty());
		assert!(
			!part
				.look_map
				.keys()
				.any(|path| path.starts_with(project.path("document")))
		);
	}
}

#[test]
fn only_an_opening_of_the_own_document_to_write_cuts() {
	let project = project();
	project.link("document", "way");
	for (script, expected) in [
		("cut; cut", 3),
		("echo >>document/$$.json", 2),
		("echo >way/$$.json", 2),
		("cd document; echo >./$$.json", 2),
		("(echo >document/$$.json)", 1),
		("echo >document/a; mv document/a document/$$.json", 1),
		("echo >document-more/$$.json", 1),
		("mkdir document/deep; echo >document/deep/$$.json", 1),
		(": >document/$$.jso", 1),
		("cut; look document/$$.json", 2),
	] {
		assert_eq!(part_count_of(&project, script), expected, "{script}");
	}
}

#[test]
fn folder_that_comes_late_or_goes_cuts_only_while_it_is_there() {
	let project = project();
	for (step_list, expected) in [
		("rm -r document; cut || :; look a", 1),
		("cut || :; mkdir document; cut", 2),
		("cut; rm -r document; cut || :", 2),
	] {
		let script = format!("{{ {step_list}; }} 2>/dev/null");
		assert_eq!(part_count_of(&project, &script), expected, "{step_list}");
	}
}

#[test]
fn process_ended_by_a_signal_keeps_what_it_did() {
	let project = project();
	let (_, part_list) = divided(&project, "look a; cut; look b; kill -KILL $$");
	assert_eq!(part_list.len(), 2);
	assert_eq!(read_list(&project, &part_list[1]), ["b"]);
}

#[test]
fn other_view_makes_every_part_unknown() {
	let project = project();
	if !project.passes("unshare -Urm true") {
		return;
	}
	let script = "look a; cut; unshare -Urm mount -t tmpfs none document-more; look b";
	let (captured, part_list) = divided(&project, script);
	assert!(captured.passed(), "{captured:?}");
	for part in &part_list {
		assert!(!part.is_complete());
		assert!(part.look_map.is_empty());
		assert!(
			part.trace_list()
				.into_iter()
				.flat_map(|trace| &trace.unseen_list)
				.any(|unseen| matches!(unseen, Unseen::NotFollowed(_)))
		);
	}
	assert!(Path::new(&project.path("document")).exists());
}

#[test]
fn part_of_a_command_that_was_ended_is_not_complete() {
	let project = project();
	let expect = |supervisor: &Supervisor, journal: &Journal| {
		let supervised = supervisor.expect_in_parts(journal, cut(&project));
		supervised.ending().begin();
		supervised
	};
	let (captured, report) =
		project.watched_as(expect, project.shell(), &["-c", "read -r line <a"]);
	assert_eq!(captured.code, None);
	assert_eq!(report.part_list.len(), 1);
	assert!(!report.part_list[0].is_complete());
}

#[test]
fn file_handed_over_by_a_socket_counts_where_it_is_read() {
	let project = project();
	project.write("hand_over.c", HAND_OVER);
	assert!(project.passes("cc -o hand-over hand_over.c"));
	let (captured, part_list) = divided(&project, "exec ./hand-over");
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(part_list.len(), 3);
	assert!(
		part_list
			.iter()
			.all(|part| read_list(&project, part) == ["a"])
	);
}

#[test]
fn call_that_is_under_way_at_a_cut_counts_on_both_sides() {
	let project = project();
	project.write("blocked_open.c", BLOCKED_OPEN);
	assert!(project.passes("cc -pthread -o blocked-open blocked_open.c"));
	let (captured, part_list) = divided(&project, "exec ./blocked-open");
	assert!(captured.passed(), "{captured:?}");
	let waiting = project.path("waiting");
	let opened_list: Vec<u32> = part_list
		.iter()
		.map(|part| part.look_map[&waiting].opened)
		.collect();
	assert_eq!(opened_list, [1, 1]);
}

#[test]
fn listing_that_goes_on_after_a_cut_counts_once_on_each_side() {
	let project = project();
	project.write("half_list.c", HALF_LIST);
	assert!(project.passes("cc -o half-list half_list.c"));
	let (captured, part_list) = divided(&project, "exec ./half-list");
	assert!(captured.passed(), "{captured:?}");
	let root = project.path("").components().collect::<PathBuf>();
	let listed_list: Vec<u32> = part_list
		.iter()
		.map(|part| part.look_map[&root].listed)
		.collect();
	assert_eq!(listed_list, [1, 1]);
}

#[test]
fn document_that_was_not_created_cuts_nothing() {
	let project = project();
	let refused = "chmod 555 document; ! (cut) && ! cut; look a; chmod 755 document";
	let script = format!("{{ {refused}; cut; look b; }} 2>/dev/null");
	let (captured, part_list) = divided(&project, &script);
	assert!(captured.passed(), "{captured:?}");
	let [first, last] = part_list.as_slice() else {
		panic!("{part_list:?}")
	};
	assert_eq!(read_list(&project, first), ["a"]);
	assert_eq!(read_list(&project, last), ["b"]);
	assert_eq!((first.number, last.number), (0, 1));
	assert!(part_list.iter().all(Part::is_complete));
}
