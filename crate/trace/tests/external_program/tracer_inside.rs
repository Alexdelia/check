use std::fs;
use std::path::Path;

use trace::{Access, Changed, Report};

use crate::program::{example, program_on_path};
use crate::project::Project;

fn report_of(project: &Project, program: &Path, argument_list: &[&str]) -> Report {
	project.write("input", "good\n");
	let captured = project.watched_program(program, argument_list);
	assert!(captured.passed(), "{captured:?}");
	project.report()
}

fn assert_input_is_read(project: &Project, report: &Report) {
	assert_eq!(report.trace, Ok(()));
	let trace = project.watched_trace();
	assert_eq!(trace.unseen_list, []);
	let access = trace.access_map.get(&project.path("input"));
	assert_eq!(access, Some(&Access::Read));
}

#[test]
fn command_that_watches_on_its_own_is_seen_and_told() {
	let project = Project::with_supervisor();
	let report = report_of(&project, &example("watch"), &["cat", "input"]);
	assert_eq!(report.changed_list, [Changed::Listener]);
	assert_input_is_read(&project, &report);
	assert_eq!(
		fs::read_to_string(project.path("told")).unwrap(),
		"another tracer already watches this process"
	);
}

#[test]
fn strace_works_inside() {
	let project = Project::with_supervisor();
	let program = program_on_path("strace");
	let report = report_of(&project, &program, &["-f", "-o", "log", "cat", "input"]);
	assert_eq!(report.changed_list, []);
	assert_input_is_read(&project, &report);
	let log = fs::read_to_string(project.path("log")).unwrap();
	assert!(log.contains("\"input\""), "{log}");
}
