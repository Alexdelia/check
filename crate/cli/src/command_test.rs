use app::test_support::help_check::{
	assert_every_argument_is_documented, assert_help_is_lowercase,
};
use clap::CommandFactory as _;
use clap::error::ErrorKind;
use setting::Stage;

use crate::command::Cli;
use crate::test_support::parsed::{refused, run};

#[test]
fn the_definition_is_sound() {
	Cli::command().debug_assert();
}

#[test]
fn every_argument_is_documented() {
	assert_every_argument_is_documented(&Cli::command());
}

#[test]
fn help_is_lowercase() {
	assert_help_is_lowercase(&Cli::command());
}

#[test]
fn options_that_contradict_are_refused() {
	for word_list in [
		["--full", "--file=a", "x"],
		["--full", "--base=main", "x"],
		["--staged", "--commit=HEAD", "x"],
		["--plan", "--fix", "x"],
	] {
		assert_eq!(
			refused(&word_list),
			ErrorKind::ArgumentConflict,
			"{word_list:?}"
		);
	}
}

#[test]
fn an_option_after_a_name_belongs_to_the_run() {
	let parsed = run(&["clippy", "--force", "typos", "-v"]);
	assert_eq!(parsed.selection.name_list, ["clippy", "typos"]);
	assert!(parsed.selection.force && parsed.output.verbose);
}

#[test]
fn names_of_other_tools_are_accepted() {
	assert!(run(&["--dry-run"]).action.plan);
	assert_eq!(
		run(&["--files", "a", "--file", "b"])
			.selection
			.file_list
			.len(),
		2
	);
	for word in ["pre-commit", "commit"] {
		assert_eq!(
			run(&["--hook-stage", word])
				.selection
				.stage
				.map(Stage::from),
			Some(Stage::Commit)
		);
	}
}

#[test]
fn the_last_of_fail_fast_and_its_opposite_wins() {
	assert!(!run(&["--fail-fast", "--no-fail-fast"]).action.fail_fast);
	assert!(run(&["--no-fail-fast", "--fail-fast"]).action.fail_fast);
}

#[test]
fn a_value_that_means_nothing_is_refused() {
	for word_list in [["--jobs", "0"], ["--timeout", "0s"], ["--timeout", "5"]] {
		assert_eq!(
			refused(&word_list),
			ErrorKind::ValueValidation,
			"{word_list:?}"
		);
	}
	assert_eq!(refused(&["--base", ""]), ErrorKind::InvalidValue);
	assert_eq!(refused(&["--stage", "never"]), ErrorKind::InvalidValue);
}
