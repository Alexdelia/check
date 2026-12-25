use std::ffi::OsString;

use crate::misplaced_word::misplaced_word;
use crate::test_support::failure_help::failure_help;
use crate::test_support::parsed::run;

fn help(word_list: &[&str]) -> Option<String> {
	let typed: Vec<OsString> = word_list.iter().map(OsString::from).collect();
	misplaced_word(&run(word_list).selection.name_list, &typed)
		.map(|failure| failure_help(&failure))
}

#[test]
fn a_command_after_an_option_goes_first() {
	assert_eq!(
		help(&["--json", "list"]).as_deref(),
		Some("put the command first: check list --json")
	);
	assert_eq!(
		help(&["--force", "report"]).as_deref(),
		Some("put the command first: check report")
	);
}

#[test]
fn run_is_not_a_word() {
	assert_eq!(
		help(&["run"]).as_deref(),
		Some("check runs without a command: check [NAME]")
	);
	assert_eq!(
		help(&["run", "typos"]).as_deref(),
		Some("check runs without a command: check typos")
	);
}

#[test]
fn a_switch_without_dashes_is_shown_with_them() {
	assert_eq!(
		help(&["fix", "typos"]).as_deref(),
		Some("check --fix typos")
	);
}

#[test]
fn a_name_of_a_check_is_left_alone() {
	assert_eq!(help(&["typos", "--force"]), None);
}
