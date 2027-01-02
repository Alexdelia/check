use std::fs;

use capture::{Call, Capture as _, System};
use insta::assert_snapshot;

use crate::hook_project::{commit, hook, project, revision};
use crate::project::{Project, engine_program};

#[test]
fn commit_repairs_a_file_that_is_wholly_staged() {
	let project = project();
	project.write("a.md", "no end");
	project.git(&["add", "a.md"]);

	let captured = commit(&project, &[]);

	assert_snapshot!("commit_repaired", project.masked(&captured));
	assert_eq!(project.blob("HEAD:a.md"), "no end\n");
	assert_eq!(
		fs::read_to_string(project.root().join("a.md")).unwrap(),
		"no end\n"
	);
}

#[test]
fn commit_reports_a_file_that_is_partly_staged_and_leaves_it_alone() {
	let project = project();
	project.write("a.md", "staged");
	project.git(&["add", "a.md"]);
	project.write("a.md", "staged\nand more");

	let captured = commit(&project, &[]);

	assert_snapshot!("commit_partial", project.masked(&captured));
	assert_eq!(project.blob(":a.md"), "staged");
	assert_eq!(
		fs::read_to_string(project.root().join("a.md")).unwrap(),
		"staged\nand more"
	);
}

#[test]
fn hint_for_a_partly_staged_file_ends_the_failure() {
	let project = project();
	project.write("a.md", "staged");
	project.git(&["add", "a.md"]);
	project.write("a.md", "staged\nand more");
	assert_eq!(commit(&project, &[]).code, Some(1_i32));

	assert_eq!(project.code(&["run", "full", "fix"]), 0_i32);
	project.git(&["add", "a.md"]);
	assert_eq!(commit(&project, &[]).code, Some(0_i32));
}

#[test]
fn repair_that_leaves_nothing_to_commit_refuses_the_commit() {
	let project = project();
	project.write("a.md", "text\n");
	project.git(&["add", "a.md"]);
	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	let before = revision(&project);
	project.write("a.md", "text");
	project.git(&["add", "a.md"]);

	let captured = commit(&project, &[]);
	let shown = project.masked(&captured);
	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert!(
		shown.contains("error: nothing left to commit: a.md had only format errors"),
		"{shown}"
	);
	assert_eq!(revision(&project), before);
}

#[test]
fn commit_of_a_path_repairs_nothing_and_judges_what_is_committed() {
	let project = project();
	project.write("a.md", "a\n");
	project.write("b.md", "b\n");
	project.git(&["add", "a.md", "b.md"]);
	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	project.write("a.md", "no end");
	project.write("b.md", "no end either");
	project.git(&["add", "b.md"]);

	let captured = commit(&project, &["a.md"]);

	assert_eq!(captured.code, Some(1_i32));
	assert!(!project.masked(&captured).contains("b.md"));
	assert_eq!(
		fs::read_to_string(project.root().join("a.md")).unwrap(),
		"no end"
	);
}

#[test]
fn merge_commit_is_judged_and_never_repaired() {
	let project = project();
	hook(
		&project,
		"pre-merge-commit",
		&format!(
			"exec {program} hook pre-merge-commit",
			program = engine_program().display()
		),
	);
	let no_verify = ["commit", "--quiet", "--no-verify", "--message", "side"];
	project.git(&["switch", "--quiet", "--create", "side"]);
	project.write("a.md", "no end");
	project.git(&["add", "a.md"]);
	project.git(&no_verify);
	project.git(&["switch", "--quiet", "topic"]);
	project.commit("other");

	let merge = project.call(&[]);
	let merged = System
		.run(
			&merge
				.env_list()
				.iter()
				.fold(
					Call::new("git", project.root()).env_clear(),
					|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
				)
				.argument_list(["merge", "--quiet", "--no-edit", "side"]),
		)
		.unwrap();

	assert_snapshot!("merge", project.masked(&merged));
	assert_eq!(
		fs::read_to_string(project.root().join("a.md")).unwrap(),
		"no end"
	);
}

#[test]
fn commit_judges_the_index_and_not_the_worktree() {
	let project = project();
	project.write("a.txt", "bad\n");
	project.git(&["add", "a.txt"]);
	project.write("a.txt", "good\n");
	assert_eq!(commit(&project, &[]).code, Some(1_i32));

	project.git(&["add", "a.txt"]);
	project.write("a.txt", "bad\n");
	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	assert_eq!(project.blob("HEAD:a.txt"), "good\n");
}

#[test]
fn hook_that_was_there_runs_first_and_its_failure_ends_the_hook() {
	let project = project();
	hook(
		&project,
		"pre-commit.legacy",
		"echo from the old hook; exit 7",
	);
	project.write("a.md", "no end");
	project.git(&["add", "a.md"]);

	let captured = System.run(&project.call(&["hook", "pre-commit"])).unwrap();
	assert_eq!(captured.code, Some(7_i32));
	assert_eq!(captured.text(), "from the old hook");
	assert_eq!(
		captured.error_text(),
		"check: stopped by pre-commit.legacy, exit code 7"
	);

	hook(&project, "pre-commit.legacy", "exit 0");
	assert_eq!(project.code(&["hook", "pre-commit"]), 0_i32);
	assert_eq!(project.blob(":a.md"), "no end\n");
}

#[test]
fn hook_with_nothing_to_do_ends_with_0() {
	let mut project = project();
	fs::remove_file(project.root().join("check.toml")).unwrap();
	project.git(&["rm", "--quiet", "--cached", "check.toml"]);
	assert_snapshot!("removed_setting", project.shown(&["hook", "pre-commit"]));
	project.git(&[
		"commit",
		"--quiet",
		"--no-verify",
		"--message",
		"without setting",
	]);
	assert_snapshot!("no_setting", project.shown(&["hook", "pre-commit"]));
	assert_eq!(
		project.shown(&["hook", "commit-msg", "check.toml"]),
		"exit Some(0)\n"
	);

	project.set("CHECK_HOOK", "1");
	assert_snapshot!("nested_hook", project.shown(&["hook", "pre-commit"]));
}

#[test]
fn message_hook_without_a_message_check_is_silent() {
	let project = project();
	project.write("a.txt", "bad\n");
	project.git(&["add", "a.txt"]);
	let message = project.path("message");
	fs::write(&message, "a\n").unwrap();

	assert_eq!(
		project.shown(&["hook", "commit-msg", message.to_str().unwrap()]),
		"exit Some(0)\n"
	);
}

#[test]
fn message_hook_judges_the_message_file() {
	let project = Project::new("[check.commit-message]\npattern = \"^feat\"\n");
	project.write("a.txt", "a\n");
	let message = project.path("message");
	let path = message.to_str().unwrap();

	fs::write(&message, "feat: a\n").unwrap();
	assert_eq!(project.code(&["hook", "commit-msg", path]), 0_i32);
	fs::write(&message, "a\n").unwrap();
	assert_snapshot!("message", project.shown(&["hook", "commit-msg", path]));
}
