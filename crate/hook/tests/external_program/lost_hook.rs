use std::fs;
use std::path::{Path, PathBuf};

use hook::{HookDirectory, HookError};

use crate::git_sandbox::GitSandbox;

const GONE: &str = "/nix/store/gone/bin/check";

fn configure(sandbox: &GitSandbox, argument_list: &[&str]) {
	drop(sandbox.git_passed(&sandbox.worktree(), &[&["config"], argument_list].concat()));
}

fn lost(sandbox: &GitSandbox) -> Option<HookError> {
	HookDirectory::lost(
		sandbox,
		&sandbox.worktree(),
		&sandbox.path("repository/.bare/hooks"),
	)
	.unwrap()
}

fn with_hook() -> GitSandbox {
	let sandbox = GitSandbox::new();
	sandbox.install(Path::new(GONE));
	sandbox
}

#[test]
fn hook_that_git_runs_is_not_lost() {
	let sandbox = with_hook();
	assert_eq!(lost(&sandbox), None);
	let own = sandbox.path("repository/.bare/hooks");
	configure(&sandbox, &["core.hooksPath", own.to_str().unwrap()]);
	assert_eq!(lost(&sandbox), None);

	let never_installed = GitSandbox::new();
	configure(&never_installed, &["core.hooksPath", ".husky/_"]);
	assert_eq!(lost(&never_installed), None);
}

#[test]
fn setting_of_every_file_that_git_reads_is_found() {
	let own = with_hook();
	configure(&own, &["core.hooksPath", ".husky/_"]);
	let plain = with_hook();
	let file = plain.path("home/global");
	fs::write(&file, "[core]\n\thooksPath = /nowhere\n").unwrap();
	let global = plain.env("GIT_CONFIG_GLOBAL", file.to_str().unwrap());
	let included = with_hook();
	fs::write(
		included.path("repository/.bare/team"),
		"[core]\n\thooksPath = .team\n",
	)
	.unwrap();
	configure(&included, &["include.path", "team"]);

	for (sandbox, value, help) in [
		(
			own,
			".husky/_",
			"config --local --unset-all core.hooksPath, or",
		),
		(
			global,
			"/nowhere",
			"config --local --replace-all core.hooksPath",
		),
		(included, ".team", "a file that the git config includes"),
	] {
		let found = lost(&sandbox).unwrap();
		assert_eq!(
			found.message,
			format!("git runs no hook of check: core.hooksPath is '{value}'")
		);
		let told = found.help.unwrap();
		assert!(told.contains(help), "{told}");
		assert!(told.ends_with(", or check hook uninstall"), "{told}");
	}
}

#[test]
fn own_folder_of_git_is_taken_out_and_no_other() {
	let sandbox = GitSandbox::new();
	let plain = sandbox.path("plain");
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "plain"]));
	let take_out = || HookDirectory::take_out_own_folder(&sandbox, &plain).unwrap();
	assert_eq!(take_out(), None);
	drop(sandbox.git_passed(&plain, &["config", "core.hooksPath", ".husky"]));
	assert_eq!(take_out(), None);
	drop(sandbox.git_passed(&plain, &["config", "core.hooksPath", ".git/hooks"]));
	assert_eq!(take_out(), Some(PathBuf::from(".git/hooks")));
	assert_eq!(sandbox.find(&plain).path(), plain.join(".git/hooks"));
}
