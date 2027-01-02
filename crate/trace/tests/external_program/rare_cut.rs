use std::sync::Arc;

use capture::Captured;
use trace::{Access, Changed, Cut, Part, Report, StartRule};

use crate::part_sum::assert_sum;
use crate::project::Project;
use crate::rare_way;

const SHORT_LIFE_COUNT: usize = 100;
const SOURCE: &str = include_str!("../fixture/rare_cut.c");
const START_COUNT: usize = 12;

fn by_document(project: &Project) -> Cut {
	Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	}
}

fn by_start() -> Cut {
	let rule: StartRule = Arc::new(|start| {
		start
			.argument_list
			.get(1)
			.is_some_and(|word| word.as_encoded_bytes().starts_with(b"#"))
	});
	Cut {
		document_folder: None,
		start_rule: Some(rule),
	}
}

fn divided(project: &Project, cut: Cut, script: &str) -> (Captured, Report) {
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", &format!("exec {script}")],
	);
	assert!(captured.passed(), "{script}: {captured:?}");
	assert_eq!(report.changed_list, [], "{script}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("document"),
	);
	(captured, report)
}

pub(crate) fn project() -> Project {
	let project = Project::with_supervisor();
	for name in ["a", "b", "document/keep"] {
		project.write(name, "a\n");
	}
	project.write("bad", "no program\n");
	project.write("rare_cut.c", SOURCE);
	assert!(project.passes("chmod +x bad && cc -pthread -o rare-cut rare_cut.c"));
	project
}

fn reads(project: &Project, part: &Part, name: &str) -> bool {
	part.access(&project.path(name)) == Some(Access::Read)
}

#[test]
fn file_opened_by_a_child_with_the_same_descriptors_counts_where_it_is_read() {
	let project = project();
	let (_, report) = divided(&project, by_document(&project), "./rare-cut shared");
	assert_eq!(report.part_list.len(), 3);
	for part in &report.part_list {
		assert!(part.is_complete());
		assert!(reads(&project, part, "a"), "{part:?}");
	}
	assert!(reads(&project, &report.part_list[0], "b"));
}

#[test]
fn orphan_of_an_inner_reaper_counts_where_it_may_have_been_started() {
	let project = project();
	let (_, report) = divided(&project, by_document(&project), "./rare-cut adopted");
	let [first, last] = report.part_list.as_slice() else {
		panic!("{list:?}", list = report.part_list)
	};
	assert!(reads(&project, first, "a") || !first.is_complete());
	assert!(reads(&project, last, "a") || !last.is_complete());
}

#[test]
fn orphan_of_the_first_process_of_a_namespace_counts_where_it_was_started() {
	let project = project();
	if !project.passes("unshare -Urpf true") {
		return;
	}
	let script = "unshare -Urpf ./rare-cut 'adopted by the first'";
	let (_, report) = divided(&project, by_start(), script);
	let [first, last] = report.part_list.as_slice() else {
		panic!("{list:?}", list = report.part_list)
	};
	assert_eq!(last.argument_list[1], "#rest");
	assert!(reads(&project, first, "a") && !reads(&project, first, "b"));
	assert!(reads(&project, last, "b") && !reads(&project, last, "a"));
}

#[test]
fn start_that_failed_begins_no_part() {
	let project = project();
	let (_, report) = divided(&project, by_start(), "./rare-cut bad");
	let [part] = report.part_list.as_slice() else {
		panic!("{list:?}", list = report.part_list)
	};
	assert_eq!(part.argument_list, ["./rare-cut", "bad"]);
	assert!(part.is_complete());
	assert!(reads(&project, part, "a") && reads(&project, part, "b"));
	assert_eq!(part.look_count(&project.path("bad")).unwrap().opened, 2);
}

#[test]
fn start_that_failed_begins_no_part_when_nothing_comes_after_it() {
	let project = project();
	for (way, last_read) in [
		("bad in a child", "a"),
		("bad in a vfork", "a"),
		("bad at the end", "b"),
		("bad in a thread", "a"),
	] {
		let (_, report) = divided(&project, by_start(), &format!("./rare-cut '{way}'"));
		let [part] = report.part_list.as_slice() else {
			panic!("{way}: {list:?}", list = report.part_list)
		};
		assert_eq!(part.argument_list, ["./rare-cut", way]);
		assert!(part.is_complete(), "{way}");
		assert!(reads(&project, part, last_read), "{way}");
	}
}

#[test]
fn first_call_of_a_short_life_counts_only_where_it_was_made() {
	for way in ["child", "thread"] {
		let project = project();
		for at in 0..SHORT_LIFE_COUNT {
			project.write(&format!("short/{at}"), "a\n");
		}
		let script = format!("./rare-cut {way} {SHORT_LIFE_COUNT}");
		let (_, report) = divided(&project, by_document(&project), &script);
		let removed_list: Vec<usize> = report
			.part_list
			.iter()
			.map(|part| {
				part.trace
					.written_set
					.iter()
					.filter(|path| path.starts_with(project.path("short")))
					.count()
			})
			.collect();
		assert_eq!(removed_list, [SHORT_LIFE_COUNT, 0], "{way}");
	}
}

#[test]
fn part_whose_program_the_tracer_changed_is_not_complete() {
	let (project, program) = rare_way::project();
	for (way, expected) in [
		("occupied", Changed::Listener),
		("strict by seccomp", Changed::Strict),
	] {
		let script = format!(
			"cat input; {program} '{way}' '#'; cat input",
			program = program.display()
		);
		let rule: StartRule =
			Arc::new(|start| start.argument_list.last().is_some_and(|word| word == "#"));
		let cut = Cut {
			document_folder: None,
			start_rule: Some(rule),
		};
		let (_, report) = project.watched_as(
			|supervisor, journal| supervisor.expect_in_parts(journal, cut),
			project.shell(),
			&["-c", &script],
		);
		assert_eq!(report.changed_list, [expected]);
		let is_complete: Vec<bool> = report.part_list.iter().map(Part::is_complete).collect();
		assert_eq!(is_complete, [true, false], "{way}");
	}
}

#[test]
fn start_is_known_when_every_program_has_the_same_layout() {
	let project = project();
	if !project.passes("setarch -R true") {
		return;
	}
	let (_, report) = divided(&project, by_start(), "setarch -R ./rare-cut bad");
	let [part] = report.part_list.as_slice() else {
		panic!("{list:?}", list = report.part_list)
	};
	assert!(part.is_complete());
	assert_eq!(part.argument_list, ["./rare-cut", "bad"]);
	project.write(
		"again",
		&format!(
			"#!{shell}\nread -r made <made\n[ ${{#made}} -ge {START_COUNT} ] && exit\nprintf x >>made\nexec ./again '#'\n",
			shell = project.shell().display()
		),
	);
	project.write("made", "");
	assert!(project.passes("chmod +x again"));
	let (_, many) = divided(&project, by_start(), "setarch -R ./again '#'");
	assert_eq!(many.part_list.len(), START_COUNT + 2);
	assert!(many.part_list.iter().all(Part::is_complete));
}
