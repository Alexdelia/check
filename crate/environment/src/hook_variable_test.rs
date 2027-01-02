use crate::Caller;
use crate::hook_variable::{hook_warning_list, judges_pushed_ref, takes_push_variable};
use crate::test_support::command;

#[test]
fn a_variable_only_a_hook_sets_is_told() {
	let mut check = command(&["tool"]);
	let mut caller = Caller::default();
	check.pass_env_list = [
		"PRE_COMMIT_REMOTE_BRANCH",
		"PRE_COMMIT_COMMIT_MSG_FILENAME",
		"A",
	]
	.map(str::to_owned)
	.to_vec();
	assert_eq!(
		hook_warning_list(&check, &caller),
		[
			"PRE_COMMIT_REMOTE_BRANCH is only set in the push hook",
			"PRE_COMMIT_COMMIT_MSG_FILENAME is only set in the commit-msg hook",
		]
	);
	for name in ["PRE_COMMIT_REMOTE_BRANCH", "PRE_COMMIT_COMMIT_MSG_FILENAME"] {
		drop(caller.variable_map.insert(name.into(), "x".into()));
	}
	assert_eq!(hook_warning_list(&check, &caller), [""; 0]);
}

#[test]
fn a_pattern_is_told_once_and_only_where_it_gives_nothing() {
	let told = |pattern: &str, known_list: &[&str]| {
		let mut check = command(&["tool"]);
		check.pass_env_list = vec![pattern.to_owned()];
		let mut caller = Caller::default();
		for name in known_list {
			drop(caller.variable_map.insert(name.into(), "x".into()));
		}
		hook_warning_list(&check, &caller)
	};
	assert_eq!(
		told("PRE_COMMIT_*", &["PRE_COMMIT"]),
		["PRE_COMMIT_* is only set in the push and commit-msg hooks"]
	);
	assert_eq!(
		told("PRE_COMMIT_REMOTE_*", &["HOME"]),
		["PRE_COMMIT_REMOTE_* is only set in the push hook"]
	);
	assert_eq!(told("PRE_COMMIT_*", &["PRE_COMMIT_TO_REF"]), [""; 0]);
	assert_eq!(told("*", &["HOME"]), [""; 0]);
	assert_eq!(
		told("PRE_COMMIT_FROM_REF", &["PRE_COMMIT_REMOTE_NAME"]),
		[""; 0]
	);
}

#[test]
fn a_pattern_takes_a_variable_of_the_push_too() {
	for (pattern, takes) in [
		("PRE_COMMIT_*", true),
		("PRE_COMMIT_TO_REF", true),
		("PRE_COMMIT_COMMIT_MSG_FILENAME", false),
		("A", false),
	] {
		let mut check = command(&["tool"]);
		check.pass_env_list = vec![pattern.to_owned()];
		assert_eq!(takes_push_variable(&check), takes, "{pattern}");
	}
}

#[test]
fn a_ref_is_judged_only_while_git_pushes_and_when_it_is_asked_for() {
	let mut check = command(&["tool"]);
	let mut pushing = Caller::default();
	drop(
		pushing
			.variable_map
			.insert("PRE_COMMIT_REMOTE_BRANCH".into(), "x".into()),
	);
	assert!(!judges_pushed_ref(&check, &pushing));
	check.pass_env_list = vec!["PRE_COMMIT_TO_REF".to_owned()];
	assert!(judges_pushed_ref(&check, &pushing));
	assert!(!judges_pushed_ref(&check, &Caller::default()));
}
