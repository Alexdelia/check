use crate::project::{Project, ended};

#[test]
fn missing_hooks_are_a_warning() {
	let project = Project::sample();
	let doctor = project.check(&["doctor"]);
	assert_eq!(doctor.code, Some(0_i32), "{doctor:?}");
	assert!(doctor.error.contains("check hook install"), "{doctor:?}");
	assert_eq!(project.check(&["hook", "install"]).code, Some(0_i32));
	let after = project.check(&["doctor"]);
	assert!(!after.error.contains("check hook install"), "{after:?}");
}

#[test]
fn a_cache_folder_that_cannot_be_written_is_an_error() {
	let project = Project::sample();
	project.write("file", "x\n");
	let doctor = ended(
		project
			.command(&project.root())
			.arg("doctor")
			.env("CHECK_CACHE_DIR", project.root().join("file/below")),
	);
	assert_ne!(doctor.code, Some(0_i32), "{doctor:?}");
}
