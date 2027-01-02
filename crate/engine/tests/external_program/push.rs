use std::fs;

use capture::{Capture as _, Captured, System};
use insta::assert_snapshot;

use crate::hook_project::{hook, project, revision};
use crate::project::Project;

const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

fn good_and_bad(project: &Project) -> (String, String) {
	project.write("a.txt", "good\n");
	project.commit("good");
	let good = revision(project);
	project.write("a.txt", "bad\n");
	project.git(&[
		"commit",
		"--all",
		"--quiet",
		"--no-verify",
		"--message",
		"bad",
	]);
	(good, revision(project))
}

fn push(project: &Project, line_list: &[(&str, &str)]) -> Captured {
	let text: Vec<String> = line_list
		.iter()
		.map(|(local, remote)| format!("refs/heads/a {local} refs/heads/a {remote}\n"))
		.collect();
	push_text(project, &text.concat())
}

fn push_text(project: &Project, text: &str) -> Captured {
	System
		.run(
			&project
				.call(&["hook", "pre-push", "origin", "url"])
				.with_stdin(text.as_bytes()),
		)
		.unwrap()
}

#[test]
fn push_of_several_refs_ends_with_1_summary_that_names_the_red_one() {
	let project = project();
	let (good, bad) = good_and_bad(&project);
	project.write("a.txt", "good\n");
	let line = |id: &str, name: &str| format!("refs/heads/x {id} refs/heads/{name} {NO_COMMIT}\n");

	let captured = push_text(
		&project,
		&[
			line(&bad, "feat/Login"),
			line(&good, "ok1"),
			line(&bad, "same"),
		]
		.concat(),
	);

	assert_snapshot!("push", project.masked(&captured));
}

#[test]
fn hint_of_a_push_says_that_the_pushed_commit_stays_as_it_is() {
	let project = project();
	let (good, _) = good_and_bad(&project);
	project.write("a.txt", "good\n");
	project.write("a.md", "no end");
	project.git(&["add", "--all"]);
	project.git(&["commit", "--quiet", "--no-verify", "--message", "open"]);
	let pushed = revision(&project);

	let captured = push(&project, &[(&pushed, &good)]);
	let shown = project.masked(&captured);
	let (_, after) = shown
		.split_once(" repairs final-newline, then commit what it wrote: ")
		.unwrap();
	let (id, end) = after.split_once(' ').unwrap();
	assert!(pushed.starts_with(id) && id.len() == 12, "{shown}");
	assert!(end.starts_with("stays as it is\n"), "{shown}");
}

#[test]
fn push_of_1_commit_names_no_ref() {
	let project = project();
	let (good, _) = good_and_bad(&project);

	assert_eq!(push(&project, &[(&good, NO_COMMIT)]).code, Some(0_i32));
	assert_eq!(push(&project, &[(NO_COMMIT, &good)]).code, Some(0_i32));
	assert_eq!(push(&project, &[(NO_COMMIT, &good)]).text(), "");
}

#[test]
fn tag_of_something_else_than_a_commit_is_left_out() {
	let project = project();
	let (good, bad) = good_and_bad(&project);
	project.git(&["tag", "--annotate", "--message", "a", "v1", &bad]);
	let id = |name: &str| {
		project
			.run("git", &["rev-parse", name])
			.text()
			.trim()
			.to_owned()
	};
	let blob = id("HEAD:a.txt");
	let tag = id("v1");

	let left_out = push_text(
		&project,
		&format!("refs/tags/b {blob} refs/tags/b {NO_COMMIT}\n"),
	);
	assert_eq!(left_out.code, Some(0_i32));
	assert_eq!(project.masked(&left_out), "exit Some(0)\n");
	assert_eq!(push(&project, &[(&good, NO_COMMIT)]).code, Some(0_i32));

	let same = push_text(
		&project,
		&format!(
			"refs/tags/v1 {tag} refs/tags/v1 {NO_COMMIT}\nrefs/heads/a {bad} refs/heads/a {NO_COMMIT}\n"
		),
	);
	assert_eq!(same.code, Some(1_i32));
	assert_eq!(project.masked(&same).matches("KO word").count(), 1);
}

#[test]
fn kept_hook_reads_the_updates_and_the_push_is_still_judged() {
	let project = project();
	hook(
		&project,
		"pre-push.legacy",
		&format!("cat >'{file}'", file = project.path("legacy.in").display()),
	);
	project.write("a.txt", "bad\n");
	project.git(&["add", "a.txt"]);
	project.git(&["commit", "--quiet", "--no-verify", "--message", "bad"]);
	let bad = revision(&project);

	assert_eq!(push(&project, &[(&bad, NO_COMMIT)]).code, Some(1_i32));
	assert_eq!(
		fs::read_to_string(project.path("legacy.in")).unwrap(),
		format!("refs/heads/a {bad} refs/heads/a {NO_COMMIT}\n")
	);
}
