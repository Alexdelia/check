use std::env::{join_paths, split_paths, var_os};
use std::ffi::OsString;
use std::iter::once;

use crate::project::{Ended, Project, ended, program_on_path};

const BEFORE_2_31: &str = "\
for word in \"$@\"; do
	case $word in
	--config-env* | --path-format* | --ref-format* | --source*)
		echo \"error: unknown option $word\" >&2
		exit 129
		;;
	esac
done
unset GIT_CONFIG_COUNT GIT_DEFAULT_REF_FORMAT
exec ";

fn search_path(project: &Project) -> OsString {
	let real = program_on_path("git");
	let folder = project.fake_program(
		"git",
		&format!("{BEFORE_2_31}{real} \"$@\"\n", real = real.display()),
	);
	let known = var_os("PATH").expect("PATH is unset");
	join_paths(once(folder).chain(split_paths(&known))).expect("not a PATH")
}

#[test]
fn everything_works_with_the_options_of_the_oldest_git_named() {
	let project = Project::sample();
	let path = search_path(&project);
	let run = |argument_list: &[&str]| -> Ended {
		ended(
			project
				.command(&project.root())
				.args(argument_list)
				.env("PATH", &path),
		)
	};
	for argument_list in [
		["--full"].as_slice(),
		&["--full", "--staged"],
		&["--commit", "HEAD", "--full"],
		&["hook", "install"],
		&["hook", "status"],
		&["list"],
		&["doctor"],
	] {
		let passed = run(argument_list);
		assert_eq!(passed.code, Some(0_i32), "{argument_list:?}: {passed:?}");
		assert!(
			!format!(
				"{output}{error}",
				error = passed.error,
				output = passed.output
			)
			.contains("too old"),
			"{argument_list:?}: {passed:?}"
		);
	}
	project.write("data.txt", "<<<<<<< a\n=======\n>>>>>>> b\n");
	project.git(&["add", "data.txt"]);
	let refused = run(&["hook", "run", "pre-commit"]);
	assert_eq!(refused.code, Some(1_i32), "{refused:?}");
	project.write("data.txt", "allowed");
	project.git(&["add", "data.txt"]);
	let repaired = run(&["hook", "run", "pre-commit"]);
	assert_eq!(repaired.code, Some(0_i32), "{repaired:?}");
	assert_eq!(project.read("data.txt"), "allowed\n");
}
