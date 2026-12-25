use std::fs;

use capture::{Call, Capture as _, Captured, System};

use crate::hook_project::{commit, hook, revision};
use crate::project::{Project, engine_program};

const NAMED: &str = "the index changed during the check: late.md, commit again";
const SETTING: &str = "
preset = [\"final-newline\"]

[check.stager]
command = [\"stager\"]
file = [\"*.txt\"]
input = []
";
const STAGER: &str = "
[[ -e $top/quiet ]] && exit 0
cd \"$top/work\" || exit 1
unset \"${!GIT_@}\"
echo late >late.md
GIT_INDEX_FILE=$(<\"$top/index\") git add late.md
";

fn project(event: &str, index: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool("stager", STAGER);
	project.write("a.txt", "a\n");
	project.commit("a");
	fs::write(
		project.path("index"),
		project.root().join(index).to_str().unwrap(),
	)
	.unwrap();
	hook(
		&project,
		event,
		&format!(
			"exec {program} hook {event}",
			program = engine_program().display()
		),
	);
	project
}

fn assert_refused(project: &Project, captured: &Captured) {
	let shown = project.masked(captured);
	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert_eq!(shown.matches(NAMED).count(), 1, "{shown}");
}

#[test]
fn file_staged_while_the_checks_ran_ends_the_commit() {
	let project = project("pre-commit", ".git/index");
	project.write("a.txt", "b\n");
	project.git(&["add", "a.txt"]);
	let before = revision(&project);

	let captured = commit(&project, &[]);

	assert_refused(&project, &captured);
	assert_eq!(revision(&project), before);
	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	assert_eq!(project.blob("HEAD:late.md"), "late\n");
}

#[test]
fn index_of_a_commit_of_everything_is_the_one_compared() {
	let project = project("pre-commit", ".git/index.lock");
	project.write("a.txt", "b\n");
	assert_refused(&project, &commit(&project, &["--all"]));
}

#[test]
fn file_staged_beside_the_commit_of_a_path_is_no_change() {
	let project = project("pre-commit", ".git/other");
	project.write("a.txt", "b\n");

	let captured = commit(&project, &["a.txt"]);

	assert_eq!(
		captured.code,
		Some(0_i32),
		"{shown}",
		shown = project.masked(&captured)
	);
}

#[test]
fn file_staged_while_a_merge_is_judged_ends_the_merge() {
	let project = project("pre-merge-commit", ".git/index");
	let no_verify = ["commit", "--quiet", "--no-verify", "--message", "side"];
	project.git(&["switch", "--quiet", "--create", "side"]);
	project.write("a.txt", "side\n");
	project.git(&["add", "a.txt"]);
	project.git(&no_verify);
	project.git(&["switch", "--quiet", "topic"]);
	project.write("other", "other\n");
	project.commit("other");
	let known = project.call(&[]);
	let merge = known.env_list().iter().fold(
		Call::new("git", project.root()).env_clear(),
		|call, entry| call.env(&entry.name, entry.value.clone().unwrap_or_default()),
	);

	let captured = System
		.run(&merge.argument_list(["merge", "--quiet", "--no-edit", "side"]))
		.unwrap();

	assert_refused(&project, &captured);
}
