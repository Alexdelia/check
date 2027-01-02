use std::fs;

use capture::{Capture as _, Captured, System};

use crate::hook_project::revision;
use crate::project::Project;

const NO_COMMIT: &str = "0000000000000000000000000000000000000000";
const PLAIN: &str = "
[check.plain]
command = [\"guard\"]
file = [\"check.toml\"]
input = []
stage = \"push\"
";
const SETTING: &str = "
[check.guard]
command = [\"guard\"]
pass_env = [
	\"PRE_COMMIT_FROM_REF\",
	\"PRE_COMMIT_LOCAL_BRANCH\",
	\"PRE_COMMIT_REMOTE_BRANCH\",
	\"PRE_COMMIT_REMOTE_NAME\",
	\"PRE_COMMIT_TO_REF\",
]
stage = \"push\"
";
const TOOL: &str = "
echo \"${PRE_COMMIT_REMOTE_NAME-} ${PRE_COMMIT_LOCAL_BRANCH-} ${PRE_COMMIT_TO_REF-} ${PRE_COMMIT_REMOTE_BRANCH-} ${PRE_COMMIT_FROM_REF-}\" >>\"$top/guard.log\"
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
	let told = |name: &str| format!("origin refs/heads/work {head} refs/heads/{name} {NO_COMMIT}");
	assert_eq!(
		log.lines().collect::<Vec<_>>(),
		[told("master"), told("work"), told("master")]
	);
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
