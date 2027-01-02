use capture::{Call, Capture as _, Captured, System};

use crate::hook_project::{git_call, hook};
use crate::project::{Project, engine_program};

const SETTING: &str = "
preset = [\"commit-message\"]

[check.commit-message]
body = false
convention = \"conventional\"
";

fn commit(project: &Project, option_list: &[&str], change: impl Fn(Call) -> Call) -> Captured {
	let call = git_call(project).argument_list(option_list).argument_list([
		"commit",
		"--quiet",
		"--allow-empty",
	]);
	System.run(&change(call)).unwrap()
}

fn project() -> Project {
	let project = Project::new(SETTING);
	let program = engine_program().display().to_string();
	hook(
		&project,
		"commit-msg",
		&format!("exec {program} hook commit-msg \"$@\""),
	);
	project
}

fn kept(project: &Project) -> String {
	project
		.run("git", &["log", "-1", "--format=%B"])
		.text()
		.trim()
		.to_owned()
}

#[test]
fn settings_of_the_git_call_choose_the_message_that_is_judged() {
	let project = project();
	project.write("../message", "; note\nfeat: y\n");
	let path = project.path("message").display().to_string();
	let edited = |call: Call| {
		call.argument_list(["--edit", "--file", &path])
			.env("GIT_EDITOR", "true")
	};
	let captured = commit(&project, &["-c", "core.commentChar=;"], edited);
	assert_eq!(captured.code, Some(0_i32), "{}", captured.error_text());
	assert_eq!(kept(&project), "feat: y");

	project.write("../message", "feat: y\n\n# kept text\n");
	let refused = commit(&project, &["-c", "commit.cleanup=whitespace"], edited);
	assert_eq!(refused.code, Some(1_i32));
	assert!(refused.error_text().contains("commit body"));
}

#[test]
fn the_last_of_the_two_comment_settings_counts() {
	let project = project();
	project.git(&["config", "core.commentString", "%"]);
	project.git(&["config", "core.commentChar", ";"]);
	project.write("../message", "; note\nfeat: y\n");
	let path = project.path("message").display().to_string();
	let captured = commit(&project, &[], |call| {
		call.argument_list(["--edit", "--file", &path])
			.env("GIT_EDITOR", "true")
	});
	assert_eq!(captured.code, Some(0_i32), "{}", captured.error_text());
	assert_eq!(kept(&project), "feat: y");
}

#[test]
fn an_editor_that_does_nothing_is_an_editor() {
	let project = project();
	project.write("../message", "feat: w\n");
	let path = project.path("message").display().to_string();
	let captured = commit(&project, &[], |call| {
		call.argument_list(["--edit", "--file", &path])
			.env("GIT_EDITOR", ":")
	});
	assert_eq!(captured.code, Some(0_i32), "{}", captured.error_text());
	assert_eq!(kept(&project), "feat: w");
}
