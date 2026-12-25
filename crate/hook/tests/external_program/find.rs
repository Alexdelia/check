use std::fs;

use hook::{HookDirectory, HookError};

use crate::git_sandbox::GitSandbox;

fn error(sandbox: &GitSandbox, start: &str) -> HookError {
	HookDirectory::find(sandbox, &sandbox.path(start)).unwrap_err()
}

fn repaired(sandbox: &GitSandbox) {
	let found = error(sandbox, "repository/main");
	assert!(found.message.contains("relative path"), "{found}");
	let repair = sandbox.call("sh", &sandbox.path("home"), &["-c", &found.help.unwrap()]);
	assert!(repair.passed(), "{repair:?}");
	assert_eq!(
		sandbox.find(&sandbox.worktree()).path(),
		sandbox.path("repository/.bare/hooks")
	);
}

#[test]
fn every_folder_of_a_bare_repository_has_the_same_directory() {
	let sandbox = GitSandbox::new();
	fs::create_dir_all(sandbox.worktree().join("sub")).unwrap();
	for start in [
		"repository",
		"repository/.bare",
		"repository/main",
		"repository/main/sub",
	] {
		assert_eq!(
			sandbox.find(&sandbox.path(start)).path(),
			sandbox.path("repository/.bare/hooks"),
			"{start}"
		);
	}
}

#[test]
fn plain_repository_has_its_own_directory() {
	let sandbox = GitSandbox::new();
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "plain"]));
	assert_eq!(
		sandbox.find(&sandbox.path("plain")).path(),
		sandbox.path("plain/.git/hooks")
	);
}

#[test]
fn repository_of_a_running_hook_does_not_win_over_the_start() {
	let sandbox = GitSandbox::new();
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "plain"]));
	let running = sandbox.path("repository/.bare");
	let hooked = sandbox.env("GIT_DIR", running.to_str().unwrap());
	assert_eq!(
		hooked.find(&hooked.path("plain")).path(),
		hooked.path("plain/.git/hooks")
	);
}

#[test]
fn absolute_hooks_path_is_honored() {
	let sandbox = GitSandbox::new();
	let elsewhere = sandbox.path("else where");
	drop(sandbox.git_passed(
		&sandbox.worktree(),
		&["config", "core.hooksPath", elsewhere.to_str().unwrap()],
	));
	assert_eq!(sandbox.find(&sandbox.worktree()).path(), elsewhere);
}

#[test]
fn relative_hooks_path_is_refused_until_its_repair_is_run() {
	let sandbox = GitSandbox::new();
	let config = ["config", "--add", "core.hooksPath"];
	for value in ["first", ".bare/hooks"] {
		drop(sandbox.git_passed(&sandbox.worktree(), &[&config[..], &[value]].concat()));
	}
	repaired(&sandbox);
}

#[test]
fn empty_hooks_path_is_refused_until_its_repair_is_run() {
	let sandbox = GitSandbox::new();
	drop(sandbox.git_passed(&sandbox.worktree(), &["config", "core.hooksPath", ""]));
	repaired(&sandbox);
}

#[test]
fn relative_hooks_path_of_a_worktree_is_repaired_there() {
	let sandbox = GitSandbox::new();
	let worktree = sandbox.worktree();
	drop(sandbox.git_passed(&worktree, &["config", "extensions.worktreeConfig", "true"]));
	drop(sandbox.git_passed(
		&worktree,
		&["config", "--worktree", "core.hooksPath", "hooks"],
	));
	repaired(&sandbox);
}

#[test]
fn hooks_path_without_value_is_an_error() {
	let sandbox = GitSandbox::new();
	let config = sandbox.path("repository/.bare/config");
	let content = fs::read_to_string(&config).unwrap();
	fs::write(&config, format!("{content}[core]\n\thooksPath\n")).unwrap();
	let found = error(&sandbox, "repository/main");
	assert!(found.message.contains("core.hookspath"), "{found}");
}

#[test]
fn folder_out_of_any_repository_is_an_error() {
	let sandbox = GitSandbox::new();
	let found = error(&sandbox, "home");
	assert_eq!(
		found.message,
		format!(
			"{home}: git failed: not a git repository (or any of the parent directories): .git",
			home = sandbox.path("home").display()
		)
	);
}

#[test]
fn missing_folder_is_an_error() {
	let sandbox = GitSandbox::new();
	let found = error(&sandbox, "none");
	assert!(found.message.contains("cannot run git here"), "{found}");
}
