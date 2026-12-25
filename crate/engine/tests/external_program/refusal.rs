use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use insta::assert_snapshot;

use crate::project::Project;
use crate::word::word_project;

#[test]
fn setting_that_cannot_be_read_ends_with_78() {
	let project = word_project();
	let path = project.root().join("check.toml");
	fs::set_permissions(path, Permissions::from_mode(0o000)).unwrap();

	assert_snapshot!("unreadable_setting", project.shown(&["run"]));
}

#[test]
fn unknown_shell_rule_ends_with_78() {
	let mut project = word_project();
	project.set("CHECK_SHELL", "nonsense");

	assert_snapshot!("unknown_shell_rule", project.shown(&["run"]));
}

#[test]
fn program_on_the_path_that_is_not_executable_says_so() {
	let project = Project::new("[check.a]\ncommand = [\"flat\"]\ninput = [\"**\"]\n");
	fs::write(project.path("bin/flat"), "true\n").unwrap();

	assert_snapshot!("flat_program", project.shown(&["run", "full"]));
}

#[test]
fn script_that_is_not_executable_is_no_missing_program() {
	let project = Project::new("[check.a]\ncommand = [\"./dx/tool\"]\ninput = [\"**\"]\n");
	project.write("dx/tool", "true\n");

	assert_snapshot!("not_executable", project.shown(&["run", "full"]));
}
