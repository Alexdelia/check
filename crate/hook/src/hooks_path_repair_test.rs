use std::path::Path;

use capture::test_support::ScriptedCapture;

use crate::test_support::setting_answer;
use crate::{HookDirectory, HookError};

const OWN: &str = "file:.git/config\0hooks\0";

fn error(capture: &ScriptedCapture) -> HookError {
	HookDirectory::find(capture, Path::new("/work it")).unwrap_err()
}

fn repair(entry_list: &str, own_entry_list: &str) -> String {
	error(&setting_answer(entry_list, own_entry_list))
		.help
		.unwrap()
}

#[test]
fn setting_of_the_repository_alone_is_removed() {
	assert_eq!(
		repair("local\0file:.git/config\0hooks\0", OWN),
		"git -C '/work it' config --local --unset-all core.hooksPath"
	);
	assert_eq!(
		repair(
			"worktree\0file:.git/config\0first\0worktree\0file:.git/config\0hooks\0",
			OWN
		),
		"git -C '/work it' config --worktree --unset-all core.hooksPath"
	);
}

#[test]
fn setting_that_hides_another_one_is_overridden() {
	assert_eq!(
		repair(
			"global\0file:/home/config\0/shared\0local\0file:.git/config\0hooks\0",
			OWN
		),
		"git -C '/work it' config --local --replace-all core.hooksPath '/repo/.bare/hooks'"
	);
	assert_eq!(
		repair(
			"local\0file:.git/config\0a\0worktree\0file:.git/config\0hooks\0",
			OWN
		),
		"git -C '/work it' config --worktree --replace-all core.hooksPath '/repo/.bare/hooks'"
	);
	assert_eq!(
		repair(
			"local\0file:.git/team\0a\0local\0file:.git/config\0hooks\0",
			OWN
		),
		"git -C '/work it' config --local --replace-all core.hooksPath '/repo/.bare/hooks'"
	);
}

#[test]
fn setting_from_outside_is_overridden_in_the_repository() {
	for scope in ["global", "system"] {
		assert_eq!(
			repair(&format!("{scope}\0file:/home/config\0hooks\0"), ""),
			"git -C '/work it' config --local --replace-all core.hooksPath '/repo/.bare/hooks'"
		);
	}
}

#[test]
fn setting_of_an_included_file_is_removed_in_that_file() {
	assert_eq!(
		repair(
			"local\0file:.git/config\0a\0local\0file:.git/te am\0hooks\0",
			"file:.git/config\0a\0"
		),
		"core.hooksPath comes from a file that the git config includes, remove it there: git config --file '/work/.git/te am' --unset-all core.hooksPath"
	);
	assert!(repair("local\0file:/else/team\0hooks\0", "").contains("'/else/team'"));
}

#[test]
fn setting_of_the_command_line_has_no_command() {
	assert_eq!(
		repair("command\0command line:\0hooks\0", ""),
		"remove core.hooksPath from the git command line or the GIT_CONFIG_* variables"
	);
}

#[test]
fn repair_from_a_running_hook_names_its_git_directory() {
	let capture = setting_answer("local\0file:.git/config\0hooks\0", OWN).stdout(
		&["git", "rev-parse", "--path-format=absolute", "--git-dir"],
		"/do t/.git\n",
	);
	assert_eq!(
		HookDirectory::find_running(&capture, Path::new("/work"))
			.unwrap_err()
			.help
			.unwrap(),
		"git --git-dir='/do t/.git' config --local --unset-all core.hooksPath"
	);
}
