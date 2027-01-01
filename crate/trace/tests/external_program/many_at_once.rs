use std::fs;
use std::thread;

use capture::{Capture as _, System};
use launcher::launcher_argument_list;
use trace::{Access, Journal};

use crate::program::{example, launcher};
use crate::project::Project;

const AT_ONCE: usize = 64;
const DESCRIPTOR_FOLDER: &str = "/proc/self/fd";
const ROUND_COUNT: usize = 3;
const THREAD_FOLDER: &str = "/proc/self/task";

fn count(folder: &str) -> usize {
	fs::read_dir(folder).unwrap().count()
}

fn await_watchers() {
	while count(THREAD_FOLDER) > 3 {
		thread::yield_now();
	}
}

fn assert_watched(project: &Project, name: &str) {
	let journal = Journal::default();
	let supervised = project.supervisor().expect(&journal);
	let call = project
		.call(&launcher())
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument(project.shell().as_os_str())
		.argument_list(["-c", "read -r line <\"$1\"", "shell", name]);
	assert!(System.run(&call).unwrap().passed());
	supervised.report().trace.unwrap();
	let trace = journal.take_trace();
	assert_eq!(
		trace.access_map.get(&project.path(name)),
		Some(&Access::Read)
	);
	let other_count = trace
		.access_map
		.keys()
		.filter(|path| path.starts_with(project.path("many")))
		.count();
	assert_eq!(other_count, 1);
}

#[test]
fn many_commands_at_once_are_told_apart_and_leave_nothing_behind() {
	let project = Project::with_supervisor();
	let name_list: Vec<String> = (0..AT_ONCE).map(|at| format!("many/{at}")).collect();
	for name in &name_list {
		project.write(name, "a\n");
	}
	assert_watched(&project, &name_list[0]);
	await_watchers();
	let descriptor_count = count(DESCRIPTOR_FOLDER);
	for _ in 0..ROUND_COUNT {
		thread::scope(|scope| {
			for name in &name_list {
				let _handle = scope.spawn(|| assert_watched(&project, name));
			}
		});
	}
	await_watchers();
	assert_eq!(count(DESCRIPTOR_FOLDER), descriptor_count);
}

#[test]
fn many_commands_at_once_go_on_without_descriptors() {
	let project = Project::with_supervisor();
	project.write("input", "a\n");
	let crowd = example("crowd").display().to_string();
	for limit in ["40", "60"] {
		let script = format!("prlimit --nofile={limit}:{limit} \"$1\" cat input");
		for _ in 0..ROUND_COUNT {
			let captured = project.run_shell(&["-c", &script, "shell", &crowd]);
			assert!(
				captured.passed(),
				"{limit}: {text}",
				text = captured.error_text()
			);
		}
	}
}

#[test]
fn command_runs_unwatched_when_no_descriptor_is_left() {
	let project = Project::with_supervisor();
	project.write("input", "a\n");
	let exhausted = example("exhausted").display().to_string();
	let script = "prlimit --nofile=40:40 \"$1\" cat input";
	let captured = project.run_shell(&["-c", script, "shell", &exhausted]);
	assert!(captured.passed(), "{captured:?}");
}
