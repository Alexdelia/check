use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use capture::{Capture as _, System};

use crate::project::{Project, engine_program, program_on_path};
use crate::word::word_project;

const NO_COMMIT: &str = "0000000000000000000000000000000000000000";
const RECORD: &str = "echo \"$CHECK_PINNED $*\" >>\"$top/pinned.log\"";

fn pinned_project(body: &str) -> Project {
	let mut project = word_project();
	project.set("CHECK_SHELL", "inherit");
	project.tool("check", body);
	project.write("a.txt", "good\n");
	project
}

fn text(project: &Project, name: &str) -> String {
	fs::read_to_string(project.path(name)).unwrap_or_default()
}

fn legacy_hook(project: &Project, name: &str, body: &str) {
	let path = project.root().join(".git/hooks").join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	let shell = program_on_path("bash");
	let top = project.path("");
	fs::write(
		&path,
		format!(
			"#!{shell}\ntop={top}\n{body}\n",
			shell = shell.display(),
			top = top.display()
		),
	)
	.unwrap();
	fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn check_of_the_dev_shell_takes_over_with_the_same_arguments_and_its_exit() {
	let project = pinned_project(&format!("{RECORD}; echo from the pinned one; exit 9"));

	let captured = project.check(&["run", "full", "--jobs", "1"]);

	assert_eq!(captured.code, Some(9_i32));
	assert_eq!(captured.text(), "from the pinned one");
	assert_eq!(text(&project, "pinned.log"), "1 run full --jobs 1\n");
	assert_eq!(project.line_count("word.log"), 0);
}

#[test]
fn check_of_the_dev_shell_gets_the_limit_of_open_files_of_the_caller() {
	let project = pinned_project("ulimit -S -n >\"$top/limit\"");
	let engine = engine_program().display().to_string();
	let script = "ulimit -S -n 300; exec \"$0\" run full";
	drop(project.run("bash", &["-c", script, &engine]));
	assert_eq!(text(&project, "limit"), "300\n");
}

#[test]
fn check_that_was_taken_over_never_hands_over_again() {
	let project = pinned_project(&format!(
		"{RECORD}; exec -a check {program} \"$@\"",
		program = engine_program().display()
	));

	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(project.line_count("pinned.log"), 1);
	assert_eq!(project.line_count("word.log"), 1);
}

#[test]
fn setting_the_running_check_cannot_read_is_left_to_the_pinned_one() {
	let project = pinned_project(RECORD);
	project.write("check.toml", "[check.a]\nof_the_future = 1\n");

	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(project.line_count("pinned.log"), 1);
}

#[test]
fn pinned_hook_gets_the_updates_and_the_kept_hook_runs_once() {
	let project = pinned_project(&format!(
		"{RECORD}; tee \"$top/pinned.in\" | {program} \"$@\"",
		program = engine_program().display()
	));
	legacy_hook(
		&project,
		"pre-push.legacy",
		"echo run >>\"$top/legacy.log\"",
	);
	project.commit("good");
	let revision = project.run("git", &["rev-parse", "HEAD"]).text();
	let update = format!("refs/heads/a {revision} refs/heads/a {NO_COMMIT}\n");

	let call = project
		.call(&["hook", "pre-push", "origin", "url"])
		.with_stdin(update.as_bytes());
	let captured = System.run(&call).unwrap();

	assert_eq!(
		captured.code,
		Some(0_i32),
		"{error}",
		error = captured.error_text()
	);
	assert_eq!(text(&project, "pinned.in"), update);
	assert_eq!(project.line_count("pinned.log"), 1);
	assert_eq!(project.line_count("legacy.log"), 1);
	assert_eq!(project.line_count("word.log"), 1);
}
