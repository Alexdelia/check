use app::Exit;

use crate::refused_option::refused_option;
use crate::test_support::parsed::run;

fn message(word_list: &[&str]) -> Option<String> {
	refused_option(&run(word_list)).map(|failure| {
		assert_eq!(failure.exit, Exit::Usage);
		failure.message
	})
}

#[test]
fn a_repair_needs_the_worktree() {
	assert_eq!(
		message(&["--fix", "--staged"]).as_deref(),
		Some("--fix cannot be used with --staged")
	);
	assert_eq!(
		message(&["--fix", "--commit", "HEAD"]).as_deref(),
		Some("--fix cannot be used with --commit")
	);
}

#[test]
fn options_of_other_tools_are_explained() {
	assert!(message(&["--all"]).is_some());
	assert!(message(&["--all-files"]).is_some());
	assert!(message(&["--no-cache"]).is_some());
}

#[test]
fn a_name_asked_and_skipped_is_refused() {
	assert_eq!(
		message(&["typos", "--skip", "typos"]).as_deref(),
		Some("'typos' is both asked and skipped")
	);
	assert_eq!(
		message(&["--fix", "typos", "--skip", "typos"]).as_deref(),
		Some("'typos' is both asked and skipped")
	);
}

#[test]
fn a_limit_needs_stored_results_and_time_to_end() {
	assert_eq!(
		message(&["--within", "100s", "--force"]).as_deref(),
		Some("--within goes on from stored results, --force does not use them")
	);
	assert!(message(&["--within", "4s"]).is_some());
	assert_eq!(message(&["--within", "5s"]), None);
}

#[test]
fn a_plain_run_is_not_refused() {
	assert_eq!(message(&["typos", "--skip", "clippy", "--fix"]), None);
}
