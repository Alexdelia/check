use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use crate::project::{Project, ended};

#[test]
fn a_usage_error_exits_64_and_says_what_to_type() {
	let project = Project::sample();
	for (argument_list, wanted) in [
		(["wrod", "-v"].as_slice(), "did you mean word?"),
		(&["data.txt", "-v"], "check --file data.txt"),
		(&["--force", "list"], "put the command first: check list"),
		(&["run", "word"], "check runs without a command: check word"),
		(&["--fix", "--staged"], "leave out --staged"),
		(&["--full", "--file", "data.txt"], "cannot be used with"),
		(&["--all"], "check --full"),
		(&["--skip", "wrod"], "did you mean word?"),
		(&["word", "--skip", "word"], "both asked and skipped"),
		(&["--file", "../outside.txt"], "is outside of"),
		(&["--commit", "nowhere"], "nowhere"),
		(&["--base", "nowhere"], "nowhere"),
		(&["--jobs", "0"], "0 is not in 1.."),
		(&["audit", "wrod"], "did you mean word?"),
		(&["hook", "run", "post-commit"], "post-commit"),
	] {
		let refused = project.check(argument_list);
		assert_eq!(refused.code, Some(64_i32), "{argument_list:?}: {refused:?}");
		assert!(
			refused.error.contains(wanted),
			"{argument_list:?}: {refused:?}"
		);
		assert_eq!(refused.output, "", "{argument_list:?}");
	}
}

#[test]
fn a_refused_option_gives_no_tip_that_leads_to_a_second_error() {
	let project = Project::sample();
	for argument_list in [["--quiet"].as_slice(), &["--file", "-d"]] {
		let refused = project.check(argument_list);
		assert_eq!(refused.code, Some(64_i32), "{refused:?}");
		assert!(refused.error.starts_with("error: "), "{refused:?}");
		assert!(refused.error.contains("Usage: "), "{refused:?}");
		assert!(!refused.error.contains("'-- "), "{refused:?}");
	}
}

#[test]
fn an_argument_that_is_no_text_is_refused() {
	let project = Project::sample();
	let name = OsString::from_vec(b"na\xffme".to_vec());
	let refused = ended(project.command(&project.root()).arg(name));
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
}

#[test]
fn an_unknown_name_in_check_skip_is_refused() {
	let project = Project::sample();
	let refused = ended(project.command(&project.root()).env("CHECK_SKIP", "wrod"));
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
	assert!(refused.error.contains("given by CHECK_SKIP"), "{refused:?}");
}

#[test]
fn a_missing_setting_file_exits_78_and_names_init() {
	for project in [
		Project::new(&[("a.txt", "x\n")]),
		Project::bare(&[("a.txt", "x\n")]),
	] {
		for argument_list in [[].as_slice(), &["word"], &["list"], &["audit", "word"]] {
			let refused = project.check(argument_list);
			assert_eq!(refused.code, Some(78_i32), "{argument_list:?}: {refused:?}");
			assert!(refused.error.contains("check init"), "{refused:?}");
		}
	}
}

#[test]
fn a_broken_setting_file_exits_78_and_names_the_line() {
	let project = Project::new(&[("check.toml", "preset = [\n\n[check.\n")]);
	for argument_list in [[].as_slice(), &["word"], &["list"]] {
		let refused = project.check(argument_list);
		assert_eq!(refused.code, Some(78_i32), "{argument_list:?}: {refused:?}");
		assert!(refused.error.contains("check.toml:"), "{refused:?}");
	}
}

#[test]
fn a_missing_program_exits_69() {
	let project = Project::new(&[(
		"check.toml",
		"[check.gone]\ncommand = [\"no-such-program\"]\ninput = [\"check.toml\"]\n",
	)]);
	assert_eq!(project.check(&["--full"]).code, Some(69_i32));
	assert_eq!(project.check(&["audit", "gone"]).code, Some(69_i32));
}
