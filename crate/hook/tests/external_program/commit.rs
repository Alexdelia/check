use std::fs;
use std::path::{Path, PathBuf};

use hook::HookEvent;

use crate::git_sandbox::GitSandbox;
use crate::program::write_recorder;

const GONE: &str = "/nix/store/gone/bin/check";

fn commit_count(sandbox: &GitSandbox) -> usize {
	sandbox
		.git(&sandbox.worktree(), &["rev-list", "--all"])
		.text()
		.lines()
		.count()
}

fn recorded(program: &Path, sandbox: &GitSandbox, argument_list: &[&str]) -> String {
	format!(
		"{program}\n{worktree}\n{argument_text}\n",
		program = program.display(),
		worktree = sandbox.worktree().display(),
		argument_text = argument_list.join("\n")
	)
}

fn message_path(sandbox: &GitSandbox) -> PathBuf {
	sandbox.path("repository/.bare/worktrees/main/COMMIT_EDITMSG")
}

#[test]
fn commit_in_a_linked_worktree_runs_check_from_path() {
	let sandbox = GitSandbox::new();
	let check = sandbox.put_check_on_path();
	sandbox.install(Path::new(GONE));
	let committed = sandbox.commit(&sandbox.worktree());
	assert!(committed.passed(), "{committed:?}");
	assert_eq!(commit_count(&sandbox), 1);
	assert_eq!(
		sandbox.record("pre-commit.argument").unwrap(),
		recorded(&check, &sandbox, &["hook", "run", "pre-commit", "--"])
	);
	assert_eq!(
		sandbox.record("commit-msg.argument").unwrap(),
		recorded(
			&check,
			&sandbox,
			&[
				"hook",
				"run",
				"commit-msg",
				"--",
				message_path(&sandbox).to_str().unwrap(),
			]
		)
	);
}

#[test]
fn failing_check_blocks_the_commit() {
	let sandbox = GitSandbox::new().env("CHECK_RESULT", "1");
	let _check = sandbox.put_check_on_path();
	sandbox.install(Path::new(GONE));
	assert!(!sandbox.commit(&sandbox.worktree()).passed());
	assert!(sandbox.record("pre-commit.argument").is_some());
	assert_eq!(commit_count(&sandbox), 0);
}

#[test]
fn program_of_the_install_runs_when_path_has_no_check() {
	let sandbox = GitSandbox::new();
	let program = sandbox.path("it's a \"$HOME\" `store`/check");
	write_recorder(&program);
	sandbox.install(&program);
	assert!(sandbox.commit(&sandbox.worktree()).passed());
	assert_eq!(
		sandbox.record("pre-commit.argument").unwrap(),
		recorded(&program, &sandbox, &["hook", "run", "pre-commit", "--"])
	);
}

#[test]
fn missing_program_fails_on_one_line_and_blocks_the_commit() {
	let sandbox = GitSandbox::new();
	sandbox.install(Path::new(GONE));
	let committed = sandbox.commit(&sandbox.worktree());
	assert!(!committed.passed());
	assert_eq!(
		committed.error_text(),
		format!(
			"check: pre-commit hook blocked: no check program on PATH and /nix/store/gone/bin/check cannot run: enter the dev shell or put check on PATH, then run: check hook install; if check was removed on purpose: rm \"{hook}\"",
			hook = sandbox.path("repository/.bare/hooks/pre-commit").display()
		)
	);
	assert_eq!(commit_count(&sandbox), 0);
}

#[test]
fn commit_made_by_a_check_does_not_start_check_again() {
	for value in ["1", ""] {
		let sandbox = GitSandbox::new().env(hook::GUARD_VARIABLE, value);
		let _check = sandbox.put_check_on_path();
		sandbox.install(Path::new(GONE));
		assert!(sandbox.commit(&sandbox.worktree()).passed());
		assert_eq!(commit_count(&sandbox), 1);
		assert!(
			fs::read_dir(sandbox.path("record"))
				.unwrap()
				.next()
				.is_none()
		);
	}
}

#[test]
fn foreign_hook_runs_again_after_uninstall() {
	let sandbox = GitSandbox::new();
	let directory = sandbox.find(&sandbox.worktree());
	write_recorder(&directory.path().join("pre-commit"));
	sandbox.install(Path::new(GONE));
	assert_eq!(
		directory.legacy(HookEvent::PreCommit),
		Some(directory.path().join("pre-commit.legacy"))
	);
	assert!(!sandbox.commit(&sandbox.worktree()).passed());
	drop(directory.uninstall().unwrap());
	drop(sandbox.commit(&sandbox.worktree()));
	assert!(sandbox.record(".argument").is_some());
	assert_eq!(commit_count(&sandbox), 1);
}
