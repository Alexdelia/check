use std::fs;
use std::path::PathBuf;

use crate::TestEnd;
use crate::test_support::{Project, broken_message, call_variable};

fn run_with(prepare: impl Fn(PathBuf)) -> (TestEnd, usize) {
	let project = Project::new().covered();
	let step = project.tool_step(|label, call| {
		if label == "test" {
			prepare(
				call_variable(call, "CHECK_RUST_PROFILE_FOLDER")
					.unwrap()
					.into(),
			);
		}
		None
	});
	let end = project.run(&step);
	(end, project.memory.pass_count())
}

#[test]
fn unreadable_profile_folder_is_no_verdict_and_records_nothing() {
	let (end, pass_count) = run_with(|folder| {
		fs::create_dir_all(&folder).unwrap();
		fs::write(folder.join("one-1"), "file").unwrap();
	});
	assert!(broken_message(end).starts_with("cannot read the coverage of the tests: "));
	assert_eq!(pass_count, 0);
}

#[test]
fn scratch_that_disappears_is_no_verdict() {
	let (end, pass_count) =
		run_with(|folder| fs::remove_dir_all(folder.parent().unwrap()).unwrap());
	assert!(broken_message(end).starts_with("cannot read the coverage of the tests: "));
	assert_eq!(pass_count, 0);
}
