use std::thread;

use trace::Access;

use crate::project::Project;

const AWAITS: &str = "echo >started; while ! read -r line <late; do ((SECONDS < 20)) || exit 1; done 2>/dev/null; read -r line <late";
const WRITES_BACK: &str = "[ -e input ]; echo >home/started; until [ -e home/changed ]; do ((SECONDS < 30)) || exit 1; sleep 0.01; done; read -r found <input; echo old >input; [ \"$found\" = new ]";
const CHANGES: &str = "until [ -e home/started ]; do ((SECONDS < 30)) || exit 1; sleep 0.01; done; echo new >input; echo >home/changed";
const WRITES: &str = "until [ -e started ]; do ((SECONDS < 30)) || exit 1; sleep 0.01; done; sleep 0.1; echo good >late";

#[test]
fn file_that_somebody_else_writes_while_the_command_waits_for_it_is_read() {
	let project = Project::with_supervisor();
	let trace = thread::scope(|scope| {
		let _writer = scope.spawn(|| assert!(project.passes(WRITES)));
		project.trace(&["-c", AWAITS])
	});
	let access = trace.access_map.get(&project.path("late"));
	assert_eq!(access, Some(&Access::Read));
}

#[test]
fn input_somebody_changed_before_the_command_wrote_it_back_is_a_changed_input() {
	let project = Project::with_supervisor();
	project.write("input", "old\n");
	let trace = thread::scope(|scope| {
		let _writer = scope.spawn(|| assert!(project.passes(CHANGES)));
		project.trace(&["-c", WRITES_BACK])
	});
	assert_eq!(project.changed_input(&trace), Some(project.path("input")));
}

#[test]
fn lock_file_that_stays_empty_is_no_changed_input() {
	let project = Project::with_supervisor();
	for (write, expected) in [
		("exec 3>>lock", None),
		("echo >>lock", Some(project.path("lock"))),
	] {
		project.write("lock", "");
		let trace = project.trace(&["-c", &format!("read -r _ <lock; {write}")]);
		assert_eq!(project.changed_input(&trace), expected, "{write}");
	}
}

#[test]
fn relative_name_is_another_file_in_another_folder() {
	let project = Project::with_supervisor();
	project.write("one/input", "a\n");
	project.write("two/other", "a\n");
	let look = "[ -e input ]; [ -e input ]";
	let trace = project.trace(&[
		"-c",
		&format!("cd one; {look}; cd ../two; {look}; cd ../one; {look}"),
	]);
	for (name, expected) in [("one/input", Access::Stat), ("two/input", Access::Absent)] {
		let access = trace.access_map.get(&project.path(name));
		assert_eq!(access, Some(&expected), "{name}");
	}
}

#[test]
fn report_that_was_only_looked_at_before_it_is_made_anew_holds_as_it_was_left() {
	let project = Project::with_supervisor();
	for (write, expected) in [
		("echo 2 >report", None),
		("rm report; echo 2 >report", None),
		("echo 2 >draft; mv draft report", None),
		("echo 2 >>report", Some(project.path("report"))),
		(
			"mv report old; echo 2 >report",
			Some(project.path("report")),
		),
		("rm report", Some(project.path("report"))),
	] {
		project.write("report", "1\n");
		let trace = project.trace(&["-c", &format!("[ -e report ]; {write}")]);
		assert_eq!(project.changed_input(&trace), expected, "{write}");
	}
}
