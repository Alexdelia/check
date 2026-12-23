use crate::TestEnd;
use crate::test_support::{Project, ran, ran_with};

fn metadata_count(project: &Project) -> usize {
	let step = project.tool_step(|_, _| None);
	assert!(project.report(&step).passed);
	step.argument_list()
		.iter()
		.filter(|argument_list| argument_list.iter().any(|argument| argument == "metadata"))
		.count()
}

#[test]
fn metadata_is_asked_again_only_when_a_manifest_or_the_list_of_sources_changed() {
	let project = Project::new();
	assert_eq!(metadata_count(&project), 1);
	assert_eq!(metadata_count(&project), 0);
	project.write("crate/one/src/lib.rs", "other");
	assert_eq!(metadata_count(&project), 0);
	project.write("crate/two/src/bin/new.rs", "");
	assert_eq!(metadata_count(&project), 1);
	project.write("Cargo.lock", "new");
	assert_eq!(metadata_count(&project), 1);
	project.write("crate/one/Cargo.toml", "new");
	assert_eq!(metadata_count(&project), 1);
}

#[test]
fn arguments_that_choose_the_workspace_or_the_network_are_passed_on() {
	let mut project = Project::new();
	project.argument_list = ["-p", "one", "--manifest-path", "a/Cargo.toml", "--offline"]
		.map(str::to_owned)
		.to_vec();
	let step = project.tool_step(|_, _| None);
	assert!(project.report(&step).passed);
	assert_eq!(
		step.argument_list()[0],
		[
			"cargo",
			"metadata",
			"--format-version",
			"1",
			"--locked",
			"--manifest-path",
			"a/Cargo.toml",
			"--offline"
		]
	);
}

#[test]
fn unreadable_metadata_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, _| (label == "metadata").then(|| ran("noise")));
	assert_eq!(
		project.run(&step),
		TestEnd::Broken {
			message: "cannot read the output of cargo metadata".to_owned(),
			text: String::new()
		}
	);
}

#[test]
fn broken_manifest_is_a_finding() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		["metadata", "build"].contains(&label).then(|| {
			ran_with(
				101,
				"",
				"error: failed to parse manifest at `/w/Cargo.toml`\n",
			)
		})
	});
	let report = project.report(&step);
	assert!(!report.passed);
	assert_eq!(report.finding_list.len(), 1);
	assert!(report.text.contains("failed to parse manifest"));
}
