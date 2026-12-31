use crate::project::{Project, ended};

const RUN_LIST: [&[&str]; 5] = [
	&["--full"],
	&["--staged"],
	&["--file", "data.txt"],
	&["audit", "word"],
	&["hook", "run", "pre-commit"],
];

#[test]
fn run_without_a_temporary_folder_gives_its_verdict() {
	let project = Project::sample();
	let nowhere = project.outside("nowhere/at/all");
	for argument_list in RUN_LIST {
		let judged = ended(
			project
				.command(&project.root())
				.args(argument_list)
				.env("TMPDIR", &nowhere),
		);
		assert_eq!(judged.code, Some(0_i32), "{argument_list:?}: {judged:?}");
	}
}

#[test]
fn folders_that_cannot_be_written_are_the_same_refusal_everywhere() {
	let project = Project::sample();
	let nowhere = project.outside("nowhere/at/all");
	project.write("file", "x\n");
	for argument_list in RUN_LIST {
		let refused = ended(
			project
				.command(&project.root())
				.args(argument_list)
				.env("CHECK_CACHE_DIR", project.root().join("file/below"))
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
