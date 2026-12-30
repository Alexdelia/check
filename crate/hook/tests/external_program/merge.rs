use std::os::unix::fs::symlink;
use std::path::Path;

use hook::{HookChange, HookEvent};

use crate::git_sandbox::GitSandbox;
use crate::program::{write_legacy_runner, write_program};

const GONE: &str = "/nix/store/gone/bin/check";
const REFUSAL: &str = "exit 1\n";

fn install(sandbox: &GitSandbox) -> HookChange {
	let directory = sandbox.find(&sandbox.worktree());
	let change_list = directory.install(Path::new(GONE), None).unwrap();
	write_legacy_runner(
		&sandbox.path("bin/check"),
		HookEvent::PreMergeCommit,
		directory.legacy(HookEvent::PreMergeCommit).as_deref(),
	);
	change_list
		.into_iter()
		.find(|change| change.event == HookEvent::PreMergeCommit)
		.unwrap()
}

fn is_merged(sandbox: &GitSandbox) -> bool {
	let worktree = sandbox.worktree();
	let merged = sandbox.git(
		&worktree,
		&["merge", "--quiet", "--no-ff", "--no-edit", "side"],
	);
	if !merged.passed() {
		drop(sandbox.git_passed(&worktree, &["merge", "--abort"]));
	}
	merged.passed()
}

fn sandbox_with_a_side_branch() -> GitSandbox {
	let sandbox = GitSandbox::new();
	let worktree = sandbox.worktree();
	assert!(sandbox.commit(&worktree).passed());
	drop(sandbox.git_passed(&worktree, &["switch", "--quiet", "--create", "side"]));
	assert!(sandbox.commit(&worktree).passed());
	drop(sandbox.git_passed(&worktree, &["switch", "--quiet", "main"]));
	sandbox
}

#[test]
fn merge_commit_runs_its_own_hook() {
	let sandbox = sandbox_with_a_side_branch();
	let _check = sandbox.put_check_on_path();
	sandbox.install(Path::new(GONE));
	assert!(is_merged(&sandbox));
	assert!(sandbox.record("pre-merge-commit.argument").is_some());
	assert!(sandbox.record("pre-commit.argument").is_none());
}

#[test]
fn gate_linked_to_the_commit_gate_still_refuses_a_merge() {
	let sandbox = sandbox_with_a_side_branch();
	let hook = |name: &str| sandbox.path("repository/.bare/hooks").join(name);
	write_program(&hook("pre-commit"), REFUSAL);
	symlink("pre-commit", hook("pre-merge-commit")).unwrap();
	assert!(!is_merged(&sandbox));
	assert_eq!(install(&sandbox).warning, None);
	assert!(!is_merged(&sandbox));
}

#[test]
fn gate_that_calls_the_commit_gate_is_warned_about_with_a_working_repair() {
	let sandbox = sandbox_with_a_side_branch();
	let hook = |name: &str| sandbox.path("repository/.bare/hooks").join(name);
	let call = "exec \"$(git rev-parse --git-path hooks)/pre-commit\"";
	write_program(&hook("pre-commit"), REFUSAL);
	write_program(&hook("pre-merge-commit"), call);
	assert!(!is_merged(&sandbox));
	let warning = install(&sandbox).warning.unwrap();
	assert!(
		warning.ends_with("call pre-commit.legacy instead"),
		"{warning}"
	);
	write_program(
		&hook("pre-merge-commit.legacy"),
		&call.replace("/pre-commit", "/pre-commit.legacy"),
	);
	assert_eq!(install(&sandbox).warning, None);
	assert!(!is_merged(&sandbox));
}
