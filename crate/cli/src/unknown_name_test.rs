use std::fs;

use crate::test_support::failure_help::failure_help;
use crate::unknown_name::{unknown_name, unknown_skip};

fn owned(name_list: &[&str]) -> Vec<String> {
	name_list.iter().map(|&name| name.to_owned()).collect()
}

fn help(name_list: &[&str], file_list: &[&str]) -> Option<String> {
	let folder = tempfile::tempdir().expect("no temporary folder");
	for name in file_list {
		fs::write(folder.path().join(name), "").expect("no file");
	}
	unknown_name(
		&owned(name_list),
		&owned(&["clippy", "typos"]),
		folder.path(),
	)
	.map(|failure| failure_help(&failure))
}

#[test]
fn a_known_name_is_fine() {
	assert_eq!(help(&["clippy", "typos"], &["typos"]), None);
}

#[test]
fn a_near_name_is_offered() {
	assert_eq!(
		help(&["clipy"], &[]).as_deref(),
		Some("did you mean clippy? every name: check list")
	);
}

#[test]
fn a_near_command_is_offered() {
	assert_eq!(
		help(&["reprot"], &[]).as_deref(),
		Some("did you mean report? every name: check list")
	);
}

#[test]
fn a_preset_that_is_not_used_says_where_to_add_it() {
	assert_eq!(
		help(&["shellcheck"], &[]).as_deref(),
		Some("a preset has this name: add it to preset in check.toml")
	);
}

#[test]
fn a_far_name_is_sent_to_the_list() {
	assert_eq!(
		help(&["zzzzzz"], &[]).as_deref(),
		Some("every name: check list")
	);
}

#[test]
fn a_path_is_sent_to_its_option() {
	assert_eq!(
		help(&["a.rs", "src/b.rs"], &["a.rs"]).as_deref(),
		Some("check --file a.rs --file src/b.rs")
	);
}

#[test]
fn an_unknown_skip_says_where_it_came_from() {
	let known = owned(&["clippy"]);
	let by_option = unknown_skip(&owned(&["clipy"]), &[], &known).expect("accepted");
	assert_eq!(by_option.message, "no check is named 'clipy'");
	let by_variable = unknown_skip(&[], &owned(&["clipy"]), &known).expect("accepted");
	assert_eq!(
		by_variable.message,
		"no check is named 'clipy', given by CHECK_SKIP"
	);
	assert!(unknown_skip(&known, &known, &known).is_none());
}
