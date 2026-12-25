use std::fs;

use crate::TestReport;
use crate::test_support::{AnswerStep, Project, ran, test_end, test_log};

const KEEP_ALL: [&str; 3] = [
	"keep one: it passed already",
	"keep two::bin/two: it passed already",
	"keep two::run: it passed already",
];

fn passing(project: &Project) -> AnswerStep<'_> {
	project.tool_step(|label, _| {
		(label == "report coverage").then(|| {
			ran(r#"{"data":[{"files":[],"totals":{"functions":{"count":1,"covered":1},"lines":{"count":1,"covered":1},"regions":{"count":1,"covered":1}}}]}"#)
		})
	})
}

fn line_list(report: &TestReport) -> Vec<&str> {
	report
		.text
		.lines()
		.map(str::trim)
		.filter(|line| line.starts_with("run ") || line.starts_with("keep "))
		.collect()
}

fn after(project: &Project) -> Vec<String> {
	let report = project.report(&passing(project));
	assert!(report.passed);
	line_list(&report).into_iter().map(str::to_owned).collect()
}

#[test]
fn first_run_takes_all_and_the_second_starts_no_test() {
	let project = Project::new();
	let first = project.report(&passing(&project));
	assert_eq!((first.binary_run, first.binary_total), (3, 3));
	assert_eq!(
		line_list(&first),
		[
			"run  one: first run",
			"run  two::bin/two: first run",
			"run  two::run: first run"
		]
	);
	let step = passing(&project);
	let second = project.report(&step);
	assert_eq!((second.binary_run, second.binary_total), (0, 3));
	assert!(second.passed);
	assert_eq!(line_list(&second), KEEP_ALL);
	assert_eq!(step.argument_list().len(), 1);
}

#[test]
fn only_the_binary_whose_code_changed_runs() {
	let project = Project::new();
	drop(after(&project));
	project.write_binary("one-1", "new code", "map");
	assert_eq!(
		after(&project),
		["run  one: its code changed", KEEP_ALL[1], KEEP_ALL[2]]
	);
	project.write_binary("one-1", "code", "map");
	assert_eq!(after(&project), KEEP_ALL);
}

#[test]
fn changed_program_runs_the_integration_test_of_its_package() {
	let project = Project::new();
	drop(after(&project));
	project.write_binary("two", "new code", "map");
	assert_eq!(
		after(&project),
		[
			KEEP_ALL[0],
			KEEP_ALL[1],
			"run  two::run: a program it starts changed"
		]
	);
}

#[test]
fn changed_data_runs_the_package_and_its_dependents() {
	let project = Project::new();
	drop(after(&project));
	project.write("crate/two/data.txt", "new");
	assert_eq!(
		after(&project),
		[
			KEEP_ALL[0],
			"run  two::bin/two: a file it may read changed",
			"run  two::run: a file it may read changed"
		]
	);
	project.write("crate/one/data.txt", "2");
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
	project.write("crate/one/README.md", "text");
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
}

#[test]
fn failed_binary_runs_until_it_passes() {
	let project = Project::new();
	let failing = project.tool_step(|label, _| {
		(label == "test").then(|| {
			test_end(
				100,
				&[
					test_log("one", "one", &[("failed", "")]),
					test_log("two", "two", &[("ok", "")]),
				],
			)
		})
	});
	let report = project.report(&failing);
	assert!(!report.passed);
	assert_eq!((report.test_failed, report.test_passed), (1, 1));
	assert_eq!(
		after(&project),
		["run  one: it has not passed yet", KEEP_ALL[1], KEEP_ALL[2]]
	);
	assert_eq!(after(&project), KEEP_ALL);
}

#[test]
fn force_runs_all() {
	let mut project = Project::new();
	drop(after(&project));
	project.force = true;
	assert_eq!(
		after(&project),
		[
			"run  one: forced",
			"run  two::bin/two: forced",
			"run  two::run: forced"
		]
	);
}

#[test]
fn lost_profile_runs_the_binary_only_when_coverage_is_asked() {
	let mut project = Project::new().covered();
	drop(after(&project));
	assert_eq!(after(&project), KEEP_ALL);
	project.memory.forget_profile();
	assert_eq!(after(&project)[0], "run  one: its stored coverage is gone");
	project.memory.forget_profile();
	project.coverage = None;
	assert_eq!(after(&project), KEEP_ALL);
}

#[test]
fn profile_and_content_of_the_config_are_part_of_the_key() {
	let mut project = Project::new();
	project.write("dx/nextest.md", "retries = 1");
	drop(after(&project));
	let count = project.memory.pass_count();
	project.profile = Some("coverage");
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
	project.config = Some(project.path("dx/nextest.md"));
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
	assert_eq!(project.report(&passing(&project)).binary_run, 0);
	fs::write(project.path("dx/nextest.md"), "retries = 2").unwrap();
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
	fs::remove_file(project.path("dx/nextest.md")).unwrap();
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
	assert_eq!(project.memory.pass_count(), count * 5);
}

#[test]
fn full_disk_does_not_change_the_verdict() {
	let project = Project::new();
	project.memory.fill();
	let report = project.report(&passing(&project));
	assert!(report.passed);
	assert_eq!(
		report
			.text
			.matches("cannot store a passed test binary, it will run again: disk full")
			.count(),
		3
	);
	assert_eq!(project.report(&passing(&project)).binary_run, 3);
}

#[test]
fn binary_of_an_unknown_package_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		(label == "metadata")
			.then(|| ran(r#"{"packages":[],"workspace_members":[],"workspace_root":"/w"}"#))
	});
	assert_eq!(
		project.run(&step),
		crate::TestEnd::Broken {
			message: "cargo metadata does not know one".to_owned(),
			text: String::new()
		}
	);
}
