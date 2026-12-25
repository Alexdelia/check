use std::fs;
use std::path::PathBuf;

use crate::test_support::{Project, listing, ran};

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
	assert_eq!(report.ignored_input_list, [PathBuf::from("tool/made.rs")]);
	assert!(
		report
			.text
			.contains("nothing is stored: the build reads tool/made.rs, which git does not track")
	);
	assert_eq!(project.memory.pass_count(), 0);
	fs::remove_file(project.path("tool/made.rs")).unwrap();
	assert_eq!(
		project.report(&step).ignored_input_list,
		Vec::<PathBuf>::new()
	);
}
