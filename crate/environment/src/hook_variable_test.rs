use crate::Caller;
use crate::hook_variable::{hook_warning_list, takes_push_variable};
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
