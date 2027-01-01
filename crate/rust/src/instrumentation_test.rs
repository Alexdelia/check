use capture::StepEnd;

use crate::TestEnd;
use crate::test_support::{Project, ran};

#[test]
fn only_workspace_crates_are_instrumented_and_the_build_writes_no_profile() {
	let project = Project::new().covered();
	let step = project.tool_step(|label, _| (label == "test").then_some(StepEnd::Stopped));
	assert_eq!(
		project.run(&step),
		TestEnd::Stopped(crate::UnfinishedTest::default())
	);
	let wrapper = project
		.path("tool/cargo-llvm-cov")
		.to_string_lossy()
		.into_owned();
	for (name, value) in [
		("CARGO_LLVM_COV", "1"),
		("LLVM_PROFILE_FILE", "/dev/null"),
		("RUSTC_WRAPPER", &wrapper),
		("__CARGO_LLVM_COV_RUSTC_WRAPPER", "1"),
		(
			"__CARGO_LLVM_COV_RUSTC_WRAPPER_CRATE_NAMES",
			"one,one_tests,run,two,two_tool,two_tool_tests",
		),
		(
			"__CARGO_LLVM_COV_RUSTC_WRAPPER_RUSTFLAGS",
			"-C\u{1f}instrument-coverage\u{1f}--cfg=coverage",
		),
	] {
		assert_eq!(step.env(1, name).as_deref(), Some(value), "{name}");
	}
}

#[test]
fn missing_wrapper_is_named_before_the_build() {
	let mut project = Project::new().covered();
	project.env_list.clear();
	let step = project.tool_step(|label, _| (label == "build").then(|| ran("")));
	assert_eq!(
		project.run(&step),
		TestEnd::Broken {
			message: "cannot start cargo-llvm-cov: it is not on PATH; it instruments the workspace crates, add it to the environment of the project".to_owned(),
			text: String::new()
		}
	);
	assert_eq!(step.argument_list().len(), 1);
}
