use std::fs;
use std::path::Path;

use crate::project::{Ended, Project, SETTING, ended, program_on_path};

const COMMAND_LIST: [&[&str]; 12] = [
	&[],
	&["--full"],
	&["--file", "data.txt"],
	&["--staged"],
	&["word"],
	&["audit", "word"],
	&["hook", "install"],
	&["hook", "run", "pre-commit"],
	&["hook", "status"],
	&["hook", "uninstall"],
	&["init", "--print"],
	&["list"],
];
const OTHER_OWNER: &str = "\
echo \"fatal: detected dubious ownership in repository at '/a b'\" >&2
echo 'To add an exception for this directory, call:' >&2
echo >&2
echo \"	git config --global --add safe.directory '/a b'\" >&2
exit 128
";
const TOO_OLD: &str = "\
if [ \"$1\" = --version ]; then echo 'git version 2.17.1'; exit 0; fi
printf '%s\\n' \"${@:2}\"
";

fn refused_by_every_command(project: &Project, search_path: &Path, code: i32, text_list: &[&str]) {
	for argument_list in COMMAND_LIST {
		let refused = with_path(project, search_path, argument_list);
		assert_eq!(refused.code, Some(code), "{argument_list:?}: {refused:?}");
		for text in text_list {
			assert!(
				refused.error.contains(text),
				"{argument_list:?}: {refused:?}"
			);
		}
	}
}

fn with_path(project: &Project, search_path: &Path, argument_list: &[&str]) -> Ended {
	ended(
		project
			.command(&project.root())
			.args(argument_list)
			.env("PATH", search_path),
	)
}

#[test]
fn a_missing_git_is_the_same_refusal_everywhere() {
	let project = Project::sample();
	let empty = project.outside("empty");
	fs::create_dir_all(&empty).expect("no folder");
	refused_by_every_command(
		&project,
		&empty,
		69_i32,
		&["git is not on the PATH", "install git 2.30 or newer"],
	);
	let doctor = with_path(&project, &empty, &["doctor"]);
	assert_eq!(doctor.code, Some(69_i32), "{doctor:?}");
}

#[test]
fn a_git_that_is_too_old_is_the_same_refusal_everywhere() {
	let project = Project::sample();
	let folder = project.fake_program("git", TOO_OLD);
	refused_by_every_command(
		&project,
		&folder,
		69_i32,
		&["git 2.17 is too old", "install git 2.30 or newer"],
	);
	let doctor = with_path(&project, &folder, &["doctor"]);
	assert_eq!(doctor.code, Some(69_i32), "{doctor:?}");
	assert!(
		[&doctor.output, &doctor.error]
			.iter()
			.any(|text| text.contains("2.17 is too old")),
		"{doctor:?}"
	);
}

#[test]
fn a_git_1_version_too_old_is_refused_although_it_works() {
	let project = Project::sample();
	let text = format!(
		"if [[ $1 == --version ]]; then echo git version 2.29.2; exit 0; fi\nexec {real} \"$@\"\n",
		real = program_on_path("git").display()
	);
	let folder = project.fake_program("git", &text);
	refused_by_every_command(&project, &folder, 69_i32, &["git 2.29 is too old"]);
}

#[test]
fn the_repository_of_another_user_is_refused_with_the_command_that_trusts_it() {
	let project = Project::sample();
	let folder = project.fake_program("git", OTHER_OWNER);
	refused_by_every_command(
		&project,
		&folder,
		71_i32,
		&[
			"git refuses this repository: it belongs to another user",
			"git config --global --add safe.directory '/a b'",
		],
	);
}

#[test]
fn no_repository_is_the_same_refusal_everywhere() {
	let project = Project::bare(&[("check.toml", SETTING)]);
	for argument_list in [
		["--staged"].as_slice(),
		&["--commit", "HEAD"],
		&["hook", "install"],
		&["hook", "run", "pre-commit"],
		&["hook", "status"],
		&["hook", "uninstall"],
	] {
		let refused = project.check(argument_list);
		assert_eq!(refused.code, Some(64_i32), "{argument_list:?}: {refused:?}");
		assert!(
			refused.error.contains("no git repository here"),
			"{argument_list:?}: {refused:?}"
		);
	}
}
