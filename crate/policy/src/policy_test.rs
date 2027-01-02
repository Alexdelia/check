use std::collections::BTreeSet;
use std::path::Path;

use finding::{Finding, Severity};

use crate::test_support::policy_list;
use crate::{FileState, Policy};

#[test]
fn judge_fills_path_and_code_with_the_policy_name() {
	assert_eq!(
		Policy::NoComment.judge(Path::new("dir/a.rs"), b"\n// note\n", &FileState::default()),
		[Finding {
			code: Some("no-comment".to_owned()),
			column: Some(1),
			detail: None,
			is_machine: false,
			is_repairable: false,
			is_guess: false,
			line: Some(2),
			message: "comment".to_owned(),
			path: Some("dir/a.rs".into()),
			severity: Severity::Error,
		}]
	);
	assert_eq!(
		Policy::FinalNewline.judge(Path::new("a"), b"x", &FileState::default())[0].column,
		None
	);
}

#[test]
fn name_is_unique_and_version_is_set() {
	let policy_list = policy_list();
	let name_set: BTreeSet<&str> = policy_list.iter().map(Policy::name).collect();
	assert_eq!(name_set.len(), 20);
	assert!(policy_list.iter().all(|policy| policy.version() > 0));
}

#[test]
fn repairs_says_whether_repair_can_change_a_content() {
	let content = b"\xef\xbb\xbf// b \r\n// a\n// a\n\n";
	for policy in policy_list() {
		let changed = policy.repair(Path::new("a.rs"), content, &FileState::default());
		assert_eq!(changed.is_some(), policy.repairs(), "{policy:?}");
	}
}

#[test]
fn text_only_spares_the_policies_that_judge_a_binary_file() {
	let with_binary: Vec<&str> = policy_list()
		.iter()
		.filter(|policy| !policy.text_only())
		.map(Policy::name)
		.collect();
	assert_eq!(
		with_binary,
		[
			"commit-message",
			"file-name",
			"large-file",
			"link",
			"no-comment",
			"no-lint-suppression",
			"no-node",
			"no-unsafe",
			"syntax"
		]
	);
}
