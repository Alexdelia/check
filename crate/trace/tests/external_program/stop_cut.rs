use std::fs;
use std::thread;

use rustix::process::{Pid, Signal, kill_process};
use trace::{Cut, LookCount, Part, Report, Trace};

use crate::project::Project;

const CATCHES_THE_SIGNAL: &str = "trap 'echo >document/$$.json; : <b; exit 0' TERM; : <a; echo $$ >ready; while :; do read -rt 0.02 <>never; done";
const SIX_IN_A_ROW: &str = "for at in 1 2 3 4 5 6; do (: <a); : <b; if [ $at$(<hold) = 4yes ]; then echo $$ >ready; : <never; fi; echo >document/$$.json; done; exit 0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Killer {
	Check,
	Stranger,
}

fn killed(project: &Project, script: &str, killer: Killer) -> Report {
	let ready = project.path("ready");
	let (_, report) = project.watched_as(
		|supervisor, journal| {
			let supervised = supervisor.expect_in_parts(journal, cut(project));
			let halt = supervised.halt();
			drop(thread::spawn(move || {
				let text = fs::read_to_string(ready).unwrap();
				let process = Pid::from_raw(text.trim().parse().unwrap()).unwrap();
				if killer == Killer::Check {
					halt.tell();
				}
				kill_process(process, Signal::TERM).unwrap();
			}));
			supervised
		},
		project.shell(),
		&["-c", script],
	);
	report
}

fn cut(project: &Project) -> Cut {
	Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	}
}

fn own_part_list(report: &Report) -> Vec<&Part> {
	let command = report.part_list[0].process;
	report
		.part_list
		.iter()
		.filter(|part| part.process == command)
		.collect()
}

fn project() -> Project {
	let project = Project::with_supervisor();
	for name in ["a", "b", "document/keep"] {
		project.write(name, "a\n");
	}
	project.write("hold", "yes\n");
	assert!(project.passes("mkfifo never ready"));
	project
}

fn told(part: &Part) -> (usize, Vec<LookCount>, &Trace, bool, bool) {
	(
		part.number,
		part.look_map.values().copied().collect(),
		&part.trace,
		part.is_open,
		part.is_complete(),
	)
}

#[test]
fn part_that_ended_before_a_stop_is_the_one_of_a_run_without_it() {
	let project = project();
	let stopped = killed(&project, SIX_IN_A_ROW, Killer::Check);
	project.write("hold", "no\n");
	let (_, whole) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut(&project)),
		project.shell(),
		&["-c", SIX_IN_A_ROW],
	);
	let found_list = own_part_list(&stopped);
	let whole_list = own_part_list(&whole);
	assert_eq!((found_list.len(), whole_list.len()), (4, 7));
	let access_list = |part: &Part| part.trace.access_map.clone();
	for (found, expected) in found_list.iter().zip(&whole_list).take(3) {
		assert!(found.is_complete() && !found.is_open, "{found:?}");
		assert_eq!(found.look_map, expected.look_map);
		assert_eq!(access_list(found), access_list(expected));
	}
	assert!(found_list[3].is_open && found_list[3].is_complete());
	assert!(whole_list.iter().all(|part| !part.is_open));
	let child_list = |report: &Report| -> Vec<(bool, bool)> {
		let command = report.part_list[0].process;
		let child = |part: &&Part| part.process != command;
		let part_list = report.part_list.iter().filter(child);
		part_list
			.map(|part| (part.is_open, part.is_complete()))
			.collect()
	};
	assert_eq!(child_list(&stopped), [(false, true); 8]);
}

#[test]
fn document_written_after_a_stop_ends_no_part() {
	let project = project();
	let report = killed(&project, CATCHES_THE_SIGNAL, Killer::Check);
	let [part] = report.part_list.as_slice() else {
		panic!("{list:?}", list = report.part_list)
	};
	assert!(
		part.is_open && part.is_complete(),
		"{told:?}",
		told = told(part)
	);
	for name in ["a", "b"] {
		assert!(part.access(&project.path(name)).is_some(), "{name}");
	}
}

#[test]
fn process_killed_by_a_stranger_was_at_work_in_its_last_part() {
	let project = project();
	let report = killed(&project, SIX_IN_A_ROW, Killer::Stranger);
	let part_list = own_part_list(&report);
	assert_eq!(part_list.len(), 4);
	assert!(
		part_list
			.iter()
			.all(|part| !part.is_open && part.is_complete())
	);
	assert_eq!(report.at_work_list, [(part_list[3].process, 3)]);
}
