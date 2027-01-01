use std::fs;
use std::thread;

use capture::{Capture as _, System};
use launcher::launcher_argument_list;
use rustix::process::{Pid, Signal, kill_process};
use trace::{Access, Report};

use crate::program::launcher;
use crate::project::Project;

const LEAVES_LOOPS: &str = "(for one in {1..40}; do while [ -e input ] && ((SECONDS < 30)); do :; done & done) >/dev/null 2>&1 </dev/null";
const LEAVES_2: &str = "sleep 60 & setsid bash -c 'read -r line <late; echo >ready; exec sleep 60' & until [ -s ready ] || ((SECONDS >= 30)); do sleep 0.01; done";
const LOOP_COUNT: usize = 40;

#[test]
fn process_left_behind_is_named_and_its_end_is_awaited() {
	let project = Project::with_supervisor();
	project.write("late", "a\n");
	let mut supervised = project.expect();
	let call = project
		.call(&launcher())
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument(project.shell().as_os_str())
		.argument_list(["-c", &format!("({LEAVES_2}) </dev/null >/dev/null 2>&1")]);
	assert!(System.run(&call).unwrap().passed());
	let left_list = supervised.left_after_the_command();
	assert_eq!(left_list.len(), 2, "{left_list:?}");
	for process in left_list {
		kill_process(Pid::from_raw(process.cast_signed()).unwrap(), Signal::KILL).unwrap();
	}
	supervised.report().trace.unwrap();
	let trace = project.watched_trace();
	assert_eq!(
		trace.access_map.get(&project.path("late")),
		Some(&Access::Read)
	);
}

#[test]
fn command_is_ended_when_nobody_watches_any_more() {
	let mut project = Project::with_supervisor();
	project.write("a", "a\n");
	let supervised = project.expect();
	let call = project
		.call(&launcher())
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument(project.shell().as_os_str())
		.argument_list([
			"-c",
			"echo >started; while [ -e a ] && ((SECONDS < 30)); do :; done; [ -e a ] || echo end",
		]);
	let running = thread::spawn(move || System.run(&call).unwrap());
	while !project.path("started").exists() {
		thread::yield_now();
	}
	project.stop_watching();
	let ended = running.join().unwrap();
	assert_eq!((ended.code, ended.text().as_str()), (None, ""));
	supervised.report().trace.unwrap();
	let trace = project.watched_trace();
	assert_eq!(
		trace.unseen_list.len(),
		1,
		"{list:?}",
		list = trace.unseen_list
	);
}

fn left_by(project: &Project, script: &str) -> (Vec<u32>, Report) {
	let mut supervised = project.expect();
	let call = project
		.call(&launcher())
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument(project.shell().as_os_str())
		.argument_list(["-c", script]);
	assert!(System.run(&call).unwrap().passed(), "{script}");
	let left_list = supervised.left_after_the_command();
	for process in &left_list {
		let _gone_already: Option<()> =
			kill_process(Pid::from_raw(process.cast_signed()).unwrap(), Signal::KILL).ok();
	}
	(left_list, supervised.report())
}

#[test]
fn end_of_the_command_is_told_while_others_keep_calling() {
	let project = Project::with_supervisor();
	project.write("input", "a\n");
	let (left_list, _report) = left_by(&project, LEAVES_LOOPS);
	assert_eq!(left_list.len(), LOOP_COUNT);
}

#[test]
fn session_made_after_a_mount_is_known() {
	let project = Project::with_supervisor();
	if project.passes("unshare -Urm true") {
		let script = "unshare -Urm bash -c 'mount -t tmpfs none home; setsid bash -c \"echo >ready; exec sleep 60\" & until [ -s ready ] || ((SECONDS >= 30)); do sleep 0.01; done' </dev/null >/dev/null 2>&1";
		let (left_list, _report) = left_by(&project, script);
		assert_eq!(left_list.len(), 1, "{left_list:?}");
	}
}

fn child_list() -> String {
	fs::read_dir("/proc/self/task")
		.unwrap()
		.map(|entry| entry.unwrap().path().join("children"))
		.filter_map(|name| fs::read_to_string(name).ok())
		.collect()
}

#[test]
fn ended_orphan_is_reaped() {
	let project = Project::with_supervisor();
	let _first: (Vec<u32>, Report) = left_by(&project, ":");
	let guard = child_list();
	assert_eq!(guard.split_whitespace().count(), 1, "{guard}");
	for script in [
		"(sleep 0.02 &)",
		"(sleep 0.02 &); sleep 0.1",
		"(sleep 60 &)",
		":",
	] {
		let (_, report) = left_by(
			&project,
			&format!("{{ {script}; }} </dev/null >/dev/null 2>&1"),
		);
		report.trace.unwrap();
		assert_eq!(child_list(), guard, "{script}");
	}
}

#[test]
fn chain_of_sessions_that_outlives_the_command_is_ended_and_named() {
	const CHAIN: &str = "echo '((SECONDS < 30)) && [ -e input ] && setsid bash next &' >next; setsid bash next & : ";
	let project = Project::with_supervisor();
	project.write("input", "a\n");
	let mut supervised = project.expect();
	let call = project
		.call(&launcher())
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument(project.shell().as_os_str())
		.argument_list(["-c", &format!("{{ {CHAIN}; }} </dev/null >/dev/null 2>&1")]);
	assert!(System.run(&call).unwrap().passed());
	let _left: Vec<u32> = supervised.left_after_the_command();
	supervised.ending().begin();
	let report = supervised.report();
	report.trace.unwrap();
	assert_eq!(report.changed_list, []);
	assert_ne!(report.ended_list, []);
	assert!(report.ended_list.iter().all(|ended| !ended.name.is_empty()));
}
