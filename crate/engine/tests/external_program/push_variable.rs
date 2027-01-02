use std::fs;

use capture::{Capture as _, Captured, System};

use crate::hook_project::{git_call, hook, revision};
use crate::project::{Project, engine_program};

const NO_COMMIT: &str = "0000000000000000000000000000000000000000";
const PLAIN: &str = "
[check.plain]
command = [\"guard\"]
file = [\"check.toml\"]
input = []
stage = \"push\"
";
const PUSH: [&str; 3] = ["push", "--quiet", "origin"];
const SETTING: &str = "
[check.guard]
command = [\"guard\"]
pass_env = [
	\"PRE_COMMIT_FROM_REF\",
	\"PRE_COMMIT_LOCAL_BRANCH\",
	\"PRE_COMMIT_REMOTE_BRANCH\",
	\"PRE_COMMIT_REMOTE_NAME\",
	\"PRE_COMMIT_REMOTE_URL\",
	\"PRE_COMMIT_TO_REF\",
]
stage = \"push\"
";
const TOOL: &str = "
echo \"${PRE_COMMIT_REMOTE_NAME-} ${PRE_COMMIT_REMOTE_URL-} ${PRE_COMMIT_LOCAL_BRANCH-} ${PRE_COMMIT_REMOTE_BRANCH-} ${PRE_COMMIT_FROM_REF-none}..${PRE_COMMIT_TO_REF-none}\" >>\"$top/guard.log\"
[ \"${PRE_COMMIT_REMOTE_BRANCH-}\" != refs/heads/master ]
";

fn guarded(setting: &str) -> (Project, String) {
	let project = Project::new(setting);
	project.tool("guard", TOOL);
	project.commit("setting");
	let head = revision(&project);
	(project, head)
}

fn line(id: &str, name: &str) -> String {
	format!("refs/heads/work {id} refs/heads/{name} {NO_COMMIT}\n")
}

fn push(project: &Project, text: &str) -> Captured {
	System
		.run(
			&project
				.call(&["hook", "pre-push", "origin", "url"])
				.with_stdin(text.as_bytes()),
		)
		.unwrap()
}

#[test]
fn a_push_is_judged_by_the_branch_it_goes_to() {
	let (project, head) = guarded(SETTING);

	assert_eq!(push(&project, &line(&head, "master")).code, Some(1_i32));
	assert_eq!(push(&project, &line(&head, "work")).code, Some(0_i32));
	assert_eq!(push(&project, &line(&head, "work")).code, Some(0_i32));
	assert_eq!(push(&project, &line(&head, "master")).code, Some(1_i32));

	let log = fs::read_to_string(project.path("guard.log")).unwrap();
	let told = |name: &str| format!("origin url refs/heads/work refs/heads/{name} none..none");
	assert_eq!(
		log.lines().collect::<Vec<_>>(),
		[told("master"), told("work"), told("master")]
	);
}

#[test]
fn a_ref_is_judged_when_no_file_differs_from_the_remote() {
	let project = guarded(SETTING).0;
	let remote = project.path("remote.git").display().to_string();
	let program = engine_program().display().to_string();
	project.git(&["init", "--quiet", "--bare", &remote]);
	project.git(&["remote", "add", "origin", &remote]);
	hook(
		&project,
		"pre-push",
		&format!("exec {program} hook pre-push \"$@\""),
	);
	let pushed = |argument_list: &[&str]| {
		let call = git_call(&project)
			.argument_list(PUSH)
			.argument_list(argument_list);
		System.run(&call).unwrap().passed()
	};
	let base = revision(&project);
	assert!(pushed(&["HEAD:main"]));
	assert!(!pushed(&["HEAD:master"]));
	assert!(pushed(&["HEAD:side"]));
	project.git(&["commit", "--quiet", "--allow-empty", "--message", "empty"]);
	let empty = revision(&project);
	assert!(pushed(&["HEAD:main"]));
	assert!(pushed(&["--force", "HEAD~1:main"]));
	assert!(pushed(&["HEAD:new"]));
	project.git(&["tag", "v1"]);
	assert!(pushed(&["v1", ":side"]));

	let log = fs::read_to_string(project.path("guard.log")).unwrap();
	let told = |local: &str, name: &str, range: &str| {
		format!("origin {remote} {local} refs/{name} {range}")
	};
	assert_eq!(
		log.lines().collect::<Vec<_>>(),
		[
			told("HEAD", "heads/main", "none..none"),
			told("HEAD", "heads/master", &format!("{base}..{base}")),
			told("HEAD", "heads/side", &format!("{base}..{base}")),
			told("HEAD", "heads/main", &format!("{base}..{empty}")),
			told("HEAD~1", "heads/main", &format!("{empty}..{base}")),
			told("HEAD", "heads/new", &format!("{base}..{empty}")),
			told("refs/tags/v1", "tags/v1", &format!("{empty}..{empty}")),
		]
	);
}

#[test]
fn the_address_of_a_remote_is_told_nowhere() {
	let (project, head) = guarded(SETTING);
	let captured = System
		.run(
			&project
				.call(&["hook", "pre-push", "origin", "https://token@host/x"])
				.with_stdin(line(&head, "master").as_bytes()),
		)
		.unwrap();
	assert_eq!(captured.code, Some(1_i32));
	let found = git_call(&project)
		.argument_list(["grep", "--no-index", "--text", "--files-with-matches"])
		.argument_list(["token@host", "--"])
		.argument_list([project.path("tmp"), project.path("cache")]);
	assert_eq!(System.run(&found).unwrap().text(), "");
	let shown = project.masked(&captured);
	assert!(!shown.contains("token"), "{shown}");
}

#[test]
fn one_commit_pushed_to_two_branches_is_judged_for_each() {
	let (project, head) = guarded(SETTING);
	let text = [line(&head, "work"), line(&head, "master")].concat();
	let captured = push(&project, &text);
	assert_eq!(captured.code, Some(1_i32));
	assert!(
		captured.text().contains("KO guard:master"),
		"{text}",
		text = project.masked(&captured)
	);
	assert_eq!(project.line_count("guard.log"), 2);
}

#[test]
fn a_check_without_a_variable_runs_once_for_a_commit() {
	let (project, head) = guarded(PLAIN);
	let text = [line(&head, "work"), line(&head, "other")].concat();
	let captured = push(&project, &text);
	assert_eq!(captured.code, Some(0_i32));
	assert!(!captured.text().contains("work"));
	assert_eq!(project.line_count("guard.log"), 1);
}

#[test]
fn a_run_by_hand_says_where_the_variable_comes_from() {
	let (project, _) = guarded(SETTING);
	let captured = project.check(&["run", "--stage", "push"]);
	assert!(
		captured
			.text()
			.contains("warning: PRE_COMMIT_REMOTE_BRANCH is only set in the push hook"),
		"{text}",
		text = project.masked(&captured)
	);
}
