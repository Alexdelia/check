use crate::project::Project;

#[test]
fn a_test_is_replaced_by_its_program() {
	let project = Project::sample();
	let ended = project.check(&[
		"target-runner",
		"bash",
		"-c",
		"echo \"$1\"; exit 3",
		"a",
		"b",
	]);
	assert_eq!(ended.code, Some(3_i32), "{ended:?}");
	assert_eq!(ended.output, "b\n");
}

#[test]
fn a_test_that_cannot_start_is_told() {
	let ended = Project::sample().check(&["target-runner", "no-such-program"]);
	assert_eq!(ended.code, Some(71_i32), "{ended:?}");
	assert!(ended.error.contains("cannot start the test"), "{ended:?}");
}
