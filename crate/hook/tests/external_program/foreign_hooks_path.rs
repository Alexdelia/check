use std::fs;
use std::path::Path;

use hook::{HookDirectory, HookError, HookEvent};

use crate::git_sandbox::GitSandbox;
use crate::program::write_program;

const GONE: &str = "/nix/store/gone/bin/check";

fn configure(sandbox: &GitSandbox, argument_list: &[&str]) {
	drop(sandbox.git_passed(&sandbox.worktree(), &[&["config"], argument_list].concat()));
}

fn error(sandbox: &GitSandbox) -> HookError {
	HookDirectory::find(sandbox, &sandbox.worktree()).unwrap_err()
}

fn run_repair(sandbox: &GitSandbox, command: &str) {
	let repair = sandbox.call("sh", &sandbox.path("home"), &["-c", command]);
	assert!(repair.passed(), "{repair:?}");
}

#[test]
fn hooks_of_a_relative_folder_are_named_before_the_repair_stops_them() {
	let sandbox = GitSandbox::new();
	let _check = sandbox.put_check_on_path();
	let hook = sandbox.worktree().join(".githooks/pre-commit");
	write_program(&hook, "exit 1\n");
	configure(&sandbox, &["core.hooksPath", ".githooks"]);
	assert!(!sandbox.commit(&sandbox.worktree()).passed());
	for start in ["repository", "repository/main"] {
		let message = HookDirectory::find(&sandbox, &sandbox.path(start))
			.unwrap_err()
			.message;
		assert!(
			message.ends_with(&format!(
				"; the repair stops the hooks {hook}, unless each is copied to {hooks}/<event>.legacy first",
				hook = hook.display(),
				hooks = sandbox.path("repository/.bare/hooks").display()
			)),
			"{message}"
		);
	}
	let _: u64 = fs::copy(
		&hook,
		sandbox.path("repository/.bare/hooks/pre-commit.legacy"),
	)
	.unwrap();
	run_repair(&sandbox, &error(&sandbox).help.unwrap());
	sandbox.install(Path::new(GONE));
	assert_eq!(
		sandbox
			.find(&sandbox.worktree())
			.legacy(HookEvent::PreCommit),
		Some(sandbox.path("repository/.bare/hooks/pre-commit.legacy"))
	);
}

#[test]
fn repaired_repository_that_is_moved_still_runs_its_hooks() {
	let sandbox = GitSandbox::new();
	let _check = sandbox.put_check_on_path();
	let plain = sandbox.path("plain");
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "plain"]));
	drop(sandbox.git_passed(&plain, &["config", "core.hooksPath", ".git/hooks"]));
	let found = HookDirectory::find(&sandbox, &plain).unwrap_err();
	run_repair(&sandbox, &found.help.unwrap());
	drop(sandbox.find(&plain).install(Path::new(GONE), None).unwrap());
	let moved = sandbox.path("moved");
	fs::rename(plain, &moved).unwrap();
	assert!(sandbox.commit(&moved).passed());
	assert!(sandbox.record("pre-commit.argument").is_some());
}

#[test]
fn setting_of_an_included_file_is_repaired_in_that_file() {
	let sandbox = GitSandbox::new();
	let included = sandbox.path("repository/.bare/te am.config");
	fs::write(&included, "[core]\n\thooksPath = .husky\n").unwrap();
	configure(&sandbox, &["include.path", "te am.config"]);
	let help = error(&sandbox).help.unwrap();
	let (text, command) = help.split_once(": ").unwrap();
	assert_eq!(
		text,
		"core.hooksPath comes from a file that the git config includes, remove it there"
	);
	run_repair(&sandbox, command);
	assert_eq!(
		sandbox.find(&sandbox.worktree()).path(),
		sandbox.path("repository/.bare/hooks")
	);
}

#[test]
fn relative_file_origin_is_shown_from_any_folder() {
	let sandbox = GitSandbox::new();
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "plain"]));
	let config = sandbox.path("plain/.git/config");
	let content = fs::read_to_string(&config).unwrap();
	fs::write(&config, format!("{content}[include]\n\tpath = team\n")).unwrap();
	let included = sandbox.path("plain/.git/team");
	fs::write(&included, "[core]\n\thooksPath = .husky\n").unwrap();
	fs::create_dir_all(sandbox.path("plain/sub")).unwrap();
	for start in ["plain", "plain/sub", "plain/.git"] {
		let found = HookDirectory::find(&sandbox, &sandbox.path(start)).unwrap_err();
		let help = found.help.unwrap();
		assert!(help.contains(included.to_str().unwrap()), "{help}");
	}
}

#[test]
fn repair_wins_over_an_included_file_read_before() {
	let sandbox = GitSandbox::new();
	fs::write(
		sandbox.path("repository/.bare/team"),
		"[core]\n\thooksPath = .husky\n",
	)
	.unwrap();
	configure(&sandbox, &["core.hooksPath", "one"]);
	configure(&sandbox, &["include.path", "team"]);
	let config = sandbox.path("repository/.bare/config");
	let content = fs::read_to_string(&config).unwrap();
	fs::write(&config, format!("{content}[core]\n\thooksPath = two\n")).unwrap();
	run_repair(&sandbox, &error(&sandbox).help.unwrap());
	assert_eq!(
		sandbox.find(&sandbox.worktree()).path(),
		sandbox.path("repository/.bare/hooks")
	);
}

#[test]
fn folder_shared_by_a_global_setting_is_told_until_its_repair_is_run() {
	let isolated = GitSandbox::new();
	let (config, shared) = (
		isolated.path("home/gitconfig"),
		isolated.path("shared hooks"),
	);
	let sandbox = isolated.env("GIT_CONFIG_GLOBAL", config.to_str().unwrap());
	configure(
		&sandbox,
		&["--global", "core.hooksPath", shared.to_str().unwrap()],
	);
	let found = sandbox.find(&sandbox.worktree());
	assert_eq!(found.path(), shared);
	let outside = found.outside_setting().unwrap();
	assert!(
		outside.message.contains(config.to_str().unwrap()),
		"{outside}"
	);
	run_repair(&sandbox, outside.help.as_ref().unwrap());
	let repaired = sandbox.find(&sandbox.worktree());
	assert_eq!(repaired.path(), sandbox.path("repository/.bare/hooks"));
	assert_eq!(repaired.outside_setting(), None);
}

#[test]
fn relative_global_setting_is_repaired_in_the_repository() {
	let isolated = GitSandbox::new();
	let config = isolated.path("home/gitconfig");
	let sandbox = isolated.env("GIT_CONFIG_GLOBAL", config.to_str().unwrap());
	configure(&sandbox, &["--global", "core.hooksPath", ".husky"]);
	run_repair(&sandbox, &error(&sandbox).help.unwrap());
	assert_eq!(
		sandbox.find(&sandbox.worktree()).path(),
		sandbox.path("repository/.bare/hooks")
	);
	assert!(fs::read_to_string(config).unwrap().contains(".husky"));
}
