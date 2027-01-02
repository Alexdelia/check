use std::fs;

use capture::{Capture as _, System};

use crate::hook_project::{commit, git_call, hook, revision};
use crate::project::{Project, engine_program};

const SETTING: &str = "preset = [\"final-newline\"]\n[hook]\nprotect = [\"main\"]\n";

fn guarded() -> Project {
	let project = Project::new(SETTING);
	project.git(&["switch", "--quiet", "main"]);
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);
	project
}

fn stage(project: &Project, text: &str) {
	project.write("a", text);
	project.git(&["add", "a"]);
}

fn assert_refused(project: &Project, help: &str) {
	let before = revision(project);
	let captured = commit(project, &[]);
	assert_eq!(captured.code, Some(1_i32));
	assert_eq!(
		captured.error_text(),
		format!("error: main is protected by [hook] protect: commit on a branch\nhelp: {help}")
	);
	assert_eq!(revision(project), before);
}

fn assert_committed(project: &Project) {
	let captured = commit(project, &[]);
	assert_eq!(
		captured.code,
		Some(0_i32),
		"{shown}",
		shown = project.masked(&captured)
	);
}

#[test]
fn a_commit_on_a_protected_branch_is_refused_and_on_another_passes() {
	let project = guarded();
	stage(&project, "a\n");
	assert_refused(&project, "git switch --create <name>");

	project.git(&["switch", "--quiet", "--create", "work/main"]);
	assert_committed(&project);
	project.git(&["switch", "--quiet", "--detach"]);
	stage(&project, "b\n");
	assert_committed(&project);
}

#[test]
fn a_pattern_protects_every_branch_it_matches() {
	let project = guarded();
	project.write(
		"check.toml",
		"preset = [\"final-newline\"]\n[hook]\nprotect = [\"release/*\"]\n",
	);
	project.git(&["add", "check.toml"]);
	assert_committed(&project);
	project.git(&["switch", "--quiet", "--create", "release/1"]);
	stage(&project, "a\n");
	let captured = commit(&project, &[]);
	assert_eq!(captured.code, Some(1_i32));
	assert!(
		captured
			.error_text()
			.starts_with("error: release/1 is protected by [hook] protect: "),
		"{text}",
		text = captured.error_text()
	);
}

#[test]
fn a_check_by_hand_knows_no_protected_branch() {
	let project = guarded();
	stage(&project, "a\n");
	assert_eq!(project.code(&["run", "staged", "--stage", "commit"]), 0_i32);
}

#[test]
fn a_merge_that_stopped_names_the_way_back() {
	let project = guarded();
	for (branch, text) in [("side", "side\n"), ("main", "main\n")] {
		if branch == "side" {
			project.git(&["switch", "--quiet", "--create", branch]);
		} else {
			project.git(&["switch", "--quiet", branch]);
		}
		stage(&project, text);
		project.git(&["commit", "--quiet", "--no-verify", "--message", branch]);
	}
	let merge = git_call(&project).argument_list(["merge", "--quiet", "side"]);
	assert!(!System.run(&merge).unwrap().passed());
	stage(&project, "both\n");
	assert_refused(
		&project,
		"git merge --abort, then git switch --create <name> and merge there",
	);
}

#[test]
fn a_first_commit_is_refused_too() {
	let project = guarded();
	project.git(&["switch", "--quiet", "--orphan", "other"]);
	project.git(&["branch", "--quiet", "--delete", "--force", "main"]);
	project.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
	project.write("check.toml", SETTING);
	project.git(&["add", "check.toml"]);
	let captured = commit(&project, &[]);
	assert_eq!(
		captured.code,
		Some(1_i32),
		"{text}",
		text = captured.error_text()
	);
	assert!(captured.error_text().contains("main is protected"));
}

#[test]
fn a_linked_worktree_has_its_own_branch() {
	let project = guarded();
	project.git(&["worktree", "add", "--quiet", "../linked", "-b", "linked"]);
	let linked = project.path("linked").display().to_string();
	fs::write(project.path("linked/a"), "a\n").unwrap();
	project.git(&["-C", &linked, "add", "a"]);
	project.git(&["-C", &linked, "commit", "--quiet", "--message", "a"]);
	stage(&project, "a\n");
	assert_refused(&project, "git switch --create <name>");

	project.git(&["switch", "--quiet", "--create", "work"]);
	project.git(&["-C", &linked, "switch", "--quiet", "main"]);
	fs::write(project.path("linked/b"), "b\n").unwrap();
	project.git(&["-C", &linked, "add", "b"]);
	let call =
		git_call(&project).argument_list(["-C", &linked, "commit", "--quiet", "--message", "b"]);
	let captured = System.run(&call).unwrap();
	assert_eq!(captured.code, Some(1_i32));
	assert!(captured.error_text().contains("main is protected"));
}
