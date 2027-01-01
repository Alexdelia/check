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
fn a_relative_cache_folder_is_refused_by_the_name_of_its_variable() {
	let project = Project::sample();
	for (argument_list, code) in [
		(&[][..], 64_i32),
		(&["cache"][..], 64_i32),
		(&["doctor"][..], 69_i32),
	] {
		let refused = ended(
			project
				.command(&project.root())
				.args(argument_list)
				.env("CHECK_CACHE_DIR", "relative"),
		);
		assert_eq!(refused.code, Some(code), "{argument_list:?} {refused:?}");
		assert!(
			refused
				.error
				.contains("CHECK_CACHE_DIR is not an absolute path: relative"),
			"{argument_list:?} {refused:?}"
		);
	}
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

#[test]
fn listing_is_compared_with_the_one_of_git() {
	let project = Project::sample();
	project.write("later.txt", "later\n");
	for round in ["first", "from memory"] {
		let doctor = project.check(&["doctor"]);
		assert_eq!(doctor.code, Some(0_i32), "{round} {doctor:?}");
		assert!(
			format!("{doctor:?}").contains("listing"),
			"{round} {doctor:?}"
		);
		assert!(!doctor.error.contains("not as git lists it"), "{doctor:?}");
	}
}
