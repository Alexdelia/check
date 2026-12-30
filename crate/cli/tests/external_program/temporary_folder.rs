use crate::project::{Project, ended};

#[test]
fn a_temporary_folder_that_cannot_be_written_is_the_same_refusal_everywhere() {
	let project = Project::sample();
	let nowhere = project.outside("nowhere/at/all");
	for argument_list in [
		["--full"].as_slice(),
		&["--full", "--fix"],
		&["--staged"],
		&["--file", "data.txt"],
		&["audit", "word"],
		&["hook", "run", "pre-commit"],
	] {
		let refused = ended(
			project
				.command(&project.root())
				.args(argument_list)
				.env("TMPDIR", &nowhere),
		);
		assert_eq!(refused.code, Some(73_i32), "{argument_list:?}: {refused:?}");
		for text in [
			"cannot write in the temporary folder",
			"nowhere/at/all",
			"set TMPDIR to a folder you can write",
		] {
			assert!(
				refused.error.contains(text),
				"{argument_list:?}: {refused:?}"
			);
		}
	}
}
