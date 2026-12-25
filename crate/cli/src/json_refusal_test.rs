use std::ffi::OsString;
use std::iter::once;
use std::os::unix::ffi::OsStringExt as _;

use app::Exit;

use crate::json_refusal::json_usage_failure;
use crate::main_entry::APP;
use crate::test_support::failure_help::failure_help;

fn argument_list(word_list: &[&str]) -> Vec<OsString> {
	once(&"check")
		.chain(word_list)
		.map(OsString::from)
		.collect()
}

#[test]
fn a_refused_argument_is_told() {
	let failure =
		json_usage_failure(APP, &argument_list(&["--forse", "--json"])).expect("accepted");
	assert_eq!(failure.exit, Exit::Usage);
	assert_eq!(failure.message, "unexpected argument '--forse' found");
	assert_eq!(
		failure_help(&failure),
		"a similar argument exists: '--force'"
	);
}

#[test]
fn no_check_can_be_named_like_an_option() {
	for word_list in [["--quiet", "--json"], ["audit", "--json"]] {
		let failure = json_usage_failure(APP, &argument_list(&word_list)).expect("accepted");
		assert_eq!(failure_help(&failure), "check --help", "{word_list:?}");
	}
}

#[test]
fn a_missing_part_is_told_in_1_line() {
	let failure = json_usage_failure(APP, &argument_list(&["--json", "--base"])).expect("accepted");
	assert!(!failure.message.contains('\n'), "{failure:?}");
	assert_eq!(failure_help(&failure), "check --help");
}

#[test]
fn a_leading_output_flag_hides_nothing() {
	for word_list in [
		["--color", "never", "--json", "--forse"].as_slice(),
		&["--color=never", "--json", "--forse"],
		&["--markup", "--json", "--forse"],
	] {
		assert!(
			json_usage_failure(APP, &argument_list(word_list)).is_some(),
			"{word_list:?}"
		);
	}
}

#[test]
fn what_clap_accepts_or_prints_is_left_to_it() {
	for word_list in [
		["--json"].as_slice(),
		&["--json", "--help"],
		&["--json", "--version"],
		&["--forse"],
		&["hook", "run", "pre-push", "--", "--json"],
	] {
		assert_eq!(
			json_usage_failure(APP, &argument_list(word_list)),
			None,
			"{word_list:?}"
		);
	}
}

#[test]
fn an_argument_that_is_no_text_is_told() {
	let mut given = argument_list(&["--json"]);
	given.push(OsString::from_vec(b"na\xffme".to_vec()));
	let failure = json_usage_failure(APP, &given).expect("accepted");
	assert_eq!(failure.exit, Exit::Usage);
}
