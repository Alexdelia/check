use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use capture::{Call, Capture as _, Captured, System};
use insta::assert_snapshot;

use crate::project::{Project, engine_program, program_on_path};

const SETTING: &str = "
preset = [\"final-newline\"]

[check.word]
command = [\"word\"]
file = [\"*.txt\"]
input = []
";
const WORD: &str = "
echo \"$*\" >>\"$top/word.log\"
grep -n bad \"$@\" && exit 1
exit 0
";
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

fn commit(project: &Project, argument_list: &[&str]) -> Captured {
	let call = project.call(&[]);
	let commit = call
		.env_list()
		.iter()
		.fold(
			Call::new("git", project.root()).env_clear(),
			|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
		)
		.argument_list(["commit", "--quiet", "--message", "next"])
		.argument_list(argument_list);
	System.run(&commit).unwrap()
}

fn hook(project: &Project, name: &str, command: &str) {
	let path = project.root().join(".git/hooks").join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	let shell = program_on_path("bash");
	fs::write(
		&path,
		format!("#!{shell}\n{command}\n", shell = shell.display()),
	)
	.unwrap();
	fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool("word", WORD);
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

fn push(project: &Project, line_list: &[(&str, &str)]) -> Captured {
	let text = line_list
		.iter()
		.map(|(local, remote)| format!("refs/heads/a {local} refs/heads/a {remote}\n"))
		.collect::<Vec<_>>()
		.concat();
	System
		.run(
			&project
				.call(&["hook", "pre-push", "origin", "url"])
				.with_stdin(text.as_bytes()),
		)
		.unwrap()
}

fn revision(project: &Project) -> String {
	project
		.run("git", &["rev-parse", "HEAD"])
		.text()
		.trim()
		.to_owned()
}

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
fn push_judges_each_commit_once_and_keeps_the_worst_exit() {
	let project = project();
	project.write("a.txt", "good\n");
	project.commit("good");
	let good = revision(&project);
	project.write("a.txt", "bad\n");
	project.git(&[
		"commit",
		"--all",
		"--quiet",
		"--no-verify",
		"--message",
		"bad",
	]);
	let bad = revision(&project);
	project.write("a.txt", "good\n");

	let captured = push(
		&project,
		&[(&bad, NO_COMMIT), (&good, NO_COMMIT), (&bad, NO_COMMIT)],
	);

	assert_snapshot!("push", project.masked(&captured));
	assert_eq!(push(&project, &[(&good, NO_COMMIT)]).code, Some(0_i32));
	assert_eq!(push(&project, &[(NO_COMMIT, &good)]).code, Some(0_i32));
	assert_eq!(push(&project, &[(NO_COMMIT, &good)]).text(), "");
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

	hook(&project, "pre-commit.legacy", "exit 0");
	assert_eq!(project.code(&["hook", "pre-commit"]), 0_i32);
	assert_eq!(project.blob(":a.md"), "no end\n");
}

#[test]
fn hook_with_nothing_to_do_ends_with_0() {
	let mut project = project();
	fs::remove_file(project.root().join("check.toml")).unwrap();
	project.git(&["rm", "--quiet", "--cached", "check.toml"]);
	assert_snapshot!("no_setting", project.shown(&["hook", "pre-commit"]));

	project.set("CHECK_HOOK", "1");
	assert_snapshot!("nested_hook", project.shown(&["hook", "pre-commit"]));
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
