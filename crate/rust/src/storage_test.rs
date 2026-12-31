use std::fs;
use std::future::ready;
use std::path::PathBuf;

use capture::{Captured, LocalFuture, Step, StepEnd, StepRunner};

use crate::test_support::{AnswerStep, Project, listing, ran, test_log};

struct StreamStep<'step> {
	end: StepEnd,
	line_list: String,
	step: &'step AnswerStep<'step>,
}

impl StepRunner for StreamStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		if step.label != "test" {
			return self.step.run(step);
		}
		self.line_list.lines().for_each(step.line.unwrap());
		Box::pin(ready(self.end.clone()))
	}
}

fn artifact_line(project: &Project, source: &str) -> String {
	format!(
		"{{\"reason\":\"compiler-artifact\",\"package_id\":\"one-id\",\"target\":{{\"kind\":[\"lib\"],\"src_path\":\"{path}\"}}}}\n",
		path = project.path(source).display()
	)
}

#[test]
fn input_that_moved_while_the_tests_ran_stores_nothing() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		if label == "test" {
			project.write("crate/one/data.txt", "changed by somebody");
		}
		None
	});
	let report = project.report(&step);
	assert!(
		report
			.text
			.contains("nothing is stored: crate/one/data.txt changed while the tests ran")
	);
	assert_eq!(project.memory.pass_count(), 0);
	let again = project.report(&project.tool_step(|_, _| None));
	assert_eq!(again.binary_run, 3);
	assert_eq!(project.memory.pass_count(), 3);
}

#[test]
fn source_git_ignores_is_named_and_stores_nothing() {
	let project = Project::new();
	project.write("tool/made.rs", "");
	let output = format!(
		"{line}{list}",
		line = artifact_line(&project, "tool/made.rs"),
		list = listing(&project.root())
	);
	let step = project.tool_step(|label, _| (label == "build").then(|| ran(&output)));
	let report = project.report(&step);
	assert_eq!(report.unkeyed_input_list, [PathBuf::from("tool/made.rs")]);
	assert!(report.text.contains(
		"nothing is stored: the build reads tool/made.rs, which is no input of the check"
	));
	assert_eq!(project.memory.pass_count(), 0);
	fs::remove_file(project.path("tool/made.rs")).unwrap();
	assert_eq!(
		project.report(&step).unkeyed_input_list,
		Vec::<PathBuf>::new()
	);
}

#[test]
fn binary_that_ended_before_the_stop_is_stored_and_the_failure_is_named() {
	for end in [StepEnd::Stopped, StepEnd::TimedOut(Captured::default())] {
		let project = Project::new();
		let step = project.tool_step(|_, _| None);
		let streaming = StreamStep {
			end,
			line_list: [
				test_log("one", "one", &[("ok", ""), ("ignored", "")]),
				test_log("two", "run", &[("failed", "thread 'x' panicked")]),
			]
			.concat(),
			step: &step,
		};
		let shown = format!("{end:?}", end = project.run_watched(&streaming, &|_| {}));
		assert_eq!(project.memory.pass_count(), 1);
		assert!(shown.contains("message: \"t0: "), "{shown}");
		assert_eq!(project.report(&step).binary_run, 2);
	}
}

#[test]
fn binary_that_met_an_obstacle_of_the_memory_is_not_stored() {
	let project = Project::new();
	project.memory.refuse("other packages");
	let report = project.report(&project.tool_step(|_, _| None));
	assert!(report.passed, "{text}", text = report.text);
	assert!(
		report.text.contains("other packages"),
		"{text}",
		text = report.text
	);
	assert_eq!(project.memory.pass_count(), 0);
}
