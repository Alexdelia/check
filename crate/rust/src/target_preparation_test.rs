use std::fs;

use capture::StepEnd;

use crate::TestEnd;
use crate::test_support::{Project, broken_message, ran_with};

fn built_project() -> Project {
	let project = Project::new();
	project.write("target/debug/build/one/1/out/x", "");
	project
}

fn clean_list(
	project: &Project,
	answer: impl Fn() -> Option<StepEnd>,
) -> (TestEnd, Vec<Vec<String>>) {
	let step = project.tool_step(|label, _| if label == "clean" { answer() } else { None });
	let end = project.run(&step);
	let call_list = step
		.argument_list()
		.into_iter()
		.filter(|call| call.get(1).is_some_and(|part| part == "clean"))
		.collect();
	(end, call_list)
}

#[test]
fn target_folder_with_an_unknown_past_is_cleaned_once() {
	let mut project = built_project();
	project.argument_list = ["--workspace", "--manifest-path", "a/Cargo.toml"]
		.map(str::to_owned)
		.to_vec();
	let (end, call_list) = clean_list(&project, || None);
	assert!(matches!(end, TestEnd::Judged(report) if report.passed));
	assert_eq!(call_list.len(), 1);
	assert_eq!(
		call_list[0][7..],
		[
			"--profile",
			"dev",
			"--package",
			"one",
			"--package",
			"two-tool",
			"--manifest-path",
			"a/Cargo.toml"
		]
	);
	assert_eq!(clean_list(&project, || None).1, Vec::<Vec<String>>::new());
}

#[test]
fn force_always_cleans() {
	let mut project = built_project();
	assert_eq!(clean_list(&project, || None).1.len(), 1);
	project.force = true;
	assert_eq!(clean_list(&project, || None).1.len(), 1);
}

#[test]
fn folder_cargo_cannot_clean_is_removed() {
	let project = built_project();
	let step = project.tool_step(|label, _| {
		if label == "clean" {
			return Some(ran_with(101, "", "error: profile `fast` is not defined"));
		}
		if label == "build" {
			assert!(!project.path("target/debug").exists());
			return Some(ran_with(101, "", "error: x"));
		}
		None
	});
	assert!(matches!(project.run(&step), TestEnd::Judged(_)));
}

#[test]
fn stopped_clean_ends_the_run() {
	let (end, _) = clean_list(&built_project(), || Some(StepEnd::Stopped));
	assert_eq!(end, TestEnd::Stopped(crate::UnfinishedTest::default()));
}

#[test]
fn past_that_cannot_be_kept_is_no_verdict() {
	let project = Project::new();
	fs::create_dir_all(project.path("target.input.json")).unwrap();
	let (end, _) = clean_list(&project, || None);
	assert!(broken_message(end).starts_with("cannot prepare the target folder: "));
}
