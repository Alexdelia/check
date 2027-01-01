use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;
use std::path::Path;

use capture::Captured;
use capture::test_support::ScriptedCapture;
use tempfile::TempDir;

use crate::test_support::{
	COMMON_DIRECTORY, HOOK_DIRECTORY, HOOKS_PATH_SETTING, HookSandbox, setting_answer,
	setting_answer_beside, unset_setting,
};
use crate::{HookDirectory, HookError};

const FOREIGN: &str = "#!/bin/sh\necho mine\n";
const REPOSITORY_VARIABLE_LIST: [&str; 4] =
	["GIT_COMMON_DIR", "GIT_DIR", "GIT_PREFIX", "GIT_WORK_TREE"];

fn error(capture: &ScriptedCapture) -> HookError {
	HookDirectory::find(capture, Path::new("/work it")).unwrap_err()
}

fn removed_variable_list(capture: &ScriptedCapture) -> Vec<Vec<OsString>> {
	capture
		.call_list()
		.iter()
		.map(|call| {
			assert_eq!(call.directory(), Path::new("/work"));
			let mut name_list: Vec<OsString> = call
				.env_list()
				.iter()
				.filter(|setting| setting.value.is_none())
				.map(|setting| setting.name.clone())
				.collect();
			name_list.sort();
			name_list
		})
		.collect()
}

#[test]
fn directory_is_the_git_answer_without_its_newline() {
	let capture = unset_setting().answer(
		&HOOK_DIRECTORY,
		Captured {
			code: Some(0_i32),
			stderr: Vec::new(),
			stdout: b"/re \xffpo/hooks \n".to_vec(),
		},
	);
	let directory = HookDirectory::find(&capture, Path::new("/work")).unwrap();
	assert_eq!(
		directory.path(),
		Path::new(OsStr::from_bytes(b"/re \xffpo/hooks "))
	);
}

#[test]
fn repository_of_an_outer_git_command_is_not_inherited() {
	let capture = unset_setting().stdout(&HOOK_DIRECTORY, "/repo/hooks\n");
	drop(HookDirectory::find(&capture, Path::new("/work")).unwrap());
	let mut expected = REPOSITORY_VARIABLE_LIST.map(OsString::from).to_vec();
	expected.insert(1, OsString::from("GIT_CONFIG"));
	assert_eq!(
		removed_variable_list(&capture),
		[expected.clone(), expected]
	);
}

#[test]
fn repository_of_a_running_hook_is_inherited() {
	let capture = unset_setting().stdout(&HOOK_DIRECTORY, "/repo/hooks\n");
	drop(HookDirectory::find_running(&capture, Path::new("/work")).unwrap());
	let expected = vec![OsString::from("GIT_CONFIG")];
	assert_eq!(
		removed_variable_list(&capture),
		[expected.clone(), expected]
	);
}

#[test]
fn relative_setting_is_an_error_with_its_repair() {
	let found = error(&setting_answer(
		"local\0file:.git/config\0.bare/hooks\0",
		"file:.git/config\0.bare/hooks\0",
	));
	assert_eq!(
		found.message,
		"/work it: core.hooksPath is the relative path '.bare/hooks': git resolves it in each worktree and silently runs no hook where it is missing"
	);
	assert_eq!(
		found.help.unwrap(),
		"git -C '/work it' config --local --unset-all core.hooksPath"
	);
}

#[test]
fn relative_setting_names_the_hooks_of_another_worktree() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit", FOREIGN, 0o755);
	let worktree = sandbox.directory().path().parent().unwrap();
	let worktree_list = format!(
		"worktree /repo/.bare\nbare\n\nworktree {worktree}\nHEAD 0\n",
		worktree = worktree.display()
	);
	let named = |scope: &str| {
		error(&setting_answer_beside(
			&format!("{scope}\0file:.git/config\0hooks\0"),
			"file:.git/config\0hooks\0",
			&worktree_list,
		))
		.message
		.ends_with(&format!(
			"; the repair stops the hooks {hook}, unless each is copied to /repo/.bare/hooks/<event>.legacy first",
			hook = sandbox.path("pre-commit").display()
		))
	};
	assert!(named("local"));
	assert!(named("global"));
	assert!(!named("worktree"));
}

#[test]
fn setting_from_outside_the_repository_is_told_with_its_repair() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit", FOREIGN, 0o755);
	let path = sandbox.directory().path().display();
	let capture = setting_answer(&format!("global\0file:/home/config\0{path}\0"), "")
		.stdout(&HOOK_DIRECTORY, &format!("{path}\n"));
	let directory = HookDirectory::find(&capture, Path::new("/work it")).unwrap();
	assert_eq!(directory.path(), sandbox.directory().path());
	assert_eq!(
		directory.outside_setting(),
		Some(&HookError {
			help: Some(
				"git -C '/work it' config --local --replace-all core.hooksPath '/repo/.bare/hooks'"
					.to_owned()
			),
			is_of_setting: true,
			message: format!(
				"{path}: core.hooksPath is set outside this repository, by /home/config: a hook installed here runs in every repository with that setting; the repair stops the hooks {path}/pre-commit, unless each is copied to /repo/.bare/hooks/<event>.legacy first"
			),
		})
	);
}

#[test]
fn setting_is_outside_unless_the_repository_holds_it() {
	for (scope, is_outside) in [
		("command", true),
		("global", true),
		("local", false),
		("system", true),
		("worktree", false),
	] {
		let capture = setting_answer(&format!("{scope}\0file:config\0/shared\0"), "")
			.stdout(&HOOK_DIRECTORY, "/shared\n");
		let directory = HookDirectory::find(&capture, Path::new("/work")).unwrap();
		assert_eq!(directory.outside_setting().is_some(), is_outside, "{scope}");
	}
	let unset = unset_setting().stdout(&HOOK_DIRECTORY, "/repo/hooks\n");
	let directory = HookDirectory::find(&unset, Path::new("/work")).unwrap();
	assert_eq!(directory.outside_setting(), None);
}

#[test]
fn hooks_path_that_is_no_directory_is_an_error_with_its_repair() {
	let found = error(
		&setting_answer("global\0file:/home/config\0/dev/null\0", "")
			.stdout(&HOOK_DIRECTORY, "/dev/null\n"),
	);
	assert_eq!(
		found.message,
		"/dev/null: not a directory, so git runs no hook"
	);
	assert!(found.help.unwrap().contains("config --local"));
}

#[test]
fn default_hooks_path_that_is_a_file_is_an_error() {
	let root = TempDir::new().unwrap();
	let path = root.path().join("hooks");
	fs::write(&path, "").unwrap();
	let capture = unset_setting()
		.stdout(&COMMON_DIRECTORY, "/repo/.bare\n")
		.stdout(&HOOK_DIRECTORY, &format!("{path}\n", path = path.display()));
	assert_eq!(
		error(&capture),
		HookError {
			help: None,
			is_of_setting: false,
			message: format!(
				"{path}: not a directory, so git runs no hook",
				path = path.display()
			),
		}
	);
}

#[test]
fn git_refusal_keeps_its_cause_and_its_advice() {
	let capture = unset_setting().code(
		&HOOK_DIRECTORY,
		128_i32,
		"fatal: detected dubious ownership\nTo add an exception, call:\n\n\tgit config\n",
	);
	assert_eq!(
		error(&capture),
		HookError {
			help: Some("To add an exception, call: git config".to_owned()),
			is_of_setting: false,
			message: "/work it: git failed: detected dubious ownership".to_owned(),
		}
	);
}

#[test]
fn broken_setting_is_an_error() {
	let capture = ScriptedCapture::default().code(
		&HOOKS_PATH_SETTING,
		128_i32,
		"error: missing value for 'core.hookspath'",
	);
	assert_eq!(
		error(&capture).message,
		"/work it: git failed: missing value for 'core.hookspath'"
	);
}

#[test]
fn git_that_cannot_start_is_an_error() {
	let capture = ScriptedCapture::default().failure(&HOOKS_PATH_SETTING, ErrorKind::NotFound);
	assert_eq!(
		error(&capture).message,
		"/work it: cannot run git here: entity not found"
	);
}

#[test]
fn relative_answer_starts_where_git_was_asked() {
	let place = TempDir::new().unwrap();
	let root = place.path().canonicalize().unwrap();
	fs::create_dir_all(root.join("real/a/b")).unwrap();
	fs::create_dir_all(root.join("real/.git")).unwrap();
	symlink(root.join("real/a/b"), root.join("link")).unwrap();
	let capture = unset_setting().stdout(&HOOK_DIRECTORY, "../../.git/hooks\n");
	for start in ["real/a/b", "link"] {
		let directory = HookDirectory::find(&capture, &root.join(start)).unwrap();
		assert_eq!(directory.path(), root.join("real/.git/hooks"), "{start}");
	}
}

#[test]
fn empty_answer_is_an_error() {
	assert_eq!(
		error(&unset_setting().stdout(&HOOK_DIRECTORY, "\n")).message,
		"/work it: git rev-parse --git-path hooks printed no path"
	);
}
