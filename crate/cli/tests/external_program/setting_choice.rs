use std::fs;

use insta::assert_snapshot;

use crate::project::{Ended, Project, SETTING, ended};

pub(crate) const MOVED: &str = "dx/check.toml";

pub(crate) fn moved() -> Project {
	Project::new(&[
		(MOVED, SETTING),
		("data.txt", "fine\n"),
		("other.txt", "other\n"),
	])
}

fn with_variable(project: &Project, value: &str, argument_list: &[&str]) -> Ended {
	ended(
		project
			.command(&project.root())
			.args(argument_list)
			.env("CHECK_CONFIG", value),
	)
}

#[test]
fn every_command_takes_the_file_it_is_given() {
	let project = moved();
	for argument_list in [
		["list"].as_slice(),
		&["--full"],
		&["word"],
		&["--plan"],
		&["--staged", "word"],
		&["--commit", "HEAD", "word"],
	] {
		let refused = project.check(argument_list);
		assert_eq!(refused.code, Some(78_i32), "{argument_list:?}: {refused:?}");
		assert!(
			refused.error.contains("--config dx/check.toml"),
			"{refused:?}"
		);
		let typed = project.check(&[argument_list, &["--config", MOVED]].concat());
		assert_eq!(typed.code, Some(0_i32), "{argument_list:?}: {typed:?}");
		let named = with_variable(&project, MOVED, argument_list);
		assert_eq!(named.code, Some(0_i32), "{argument_list:?}: {named:?}");
	}
	let unknown = project.check(&["wrod", "--config", MOVED]);
	assert_snapshot!(unknown.error, @"
	error: no check is named 'wrod'
	help: did you mean word? every name: check list --config dx/check.toml
	");
}

#[test]
fn a_typed_path_starts_at_the_current_folder_and_a_variable_at_the_root() {
	let project = moved();
	let below = project.root().join("dx");
	let list = |value: Option<&str>, argument_list: &[&str]| {
		let mut command = project.command(&below);
		let _: &mut assert_cmd::Command = command.arg("list").args(argument_list);
		if let Some(text) = value {
			let _: &mut assert_cmd::Command = command.env("CHECK_CONFIG", text);
		}
		ended(&mut command).code
	};
	assert_eq!(list(None, &["--config", "check.toml"]), Some(0_i32));
	assert_eq!(list(None, &["--config", MOVED]), Some(78_i32));
	assert_eq!(list(Some(MOVED), &[]), Some(0_i32));
	assert_eq!(list(Some("check.toml"), &[]), Some(78_i32));
	assert_eq!(list(Some(""), &["--config", "check.toml"]), Some(0_i32));
}

#[test]
fn two_settings_are_refused_until_one_is_named() {
	let project = moved();
	project.write("check.toml", "preset = [\"final-newline\"]\n");
	for argument_list in [["list"].as_slice(), &["--full"]] {
		let refused = with_variable(&project, MOVED, argument_list);
		assert_eq!(refused.code, Some(64_i32), "{refused:?}");
		assert_snapshot!("two_settings", refused.error);
	}
	let typed = with_variable(&project, MOVED, &["list", "--config", MOVED]);
	assert!(typed.output.contains("word"), "{typed:?}");
}

#[test]
fn a_check_turned_off_stays_in_the_list() {
	let project = Project::new(&[(
		"check.toml",
		"preset = [\"final-newline\"]\n\n[check.typos]\nenable = false\n",
	)]);
	assert_snapshot!(project.check(&["list"]).output, @"
	final-newline  commit    file  final-newline
	typos          disabled
	");
	let document = project.check(&["list", "--json"]).document();
	assert_eq!(document["disabled"][0], "typos");
}

#[test]
fn init_writes_the_file_it_is_given() {
	let project = Project::new(&[("a.toml", "a = 1\n")]);
	let printed = project.check(&["init", "--config", MOVED, "--print"]);
	assert_eq!(printed.code, Some(0_i32), "{printed:?}");
	assert!(!project.root().join("dx").exists());

	let init = project.check(&["init", "--config", MOVED]);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert_snapshot!("init", [init.output, init.error].concat());
	assert_eq!(project.read(MOVED), printed.output);
	assert!(!project.root().join("check.toml").exists());
	project.commit();
	let run = project.check(&["--full", "--config", MOVED]);
	assert_eq!(run.code, Some(0_i32), "{run:?}");

	for again in [
		project.check(&["init", "--config", MOVED]),
		with_variable(&project, MOVED, &["init"]),
	] {
		assert_eq!(again.code, Some(64_i32), "{again:?}");
		assert!(again.error.contains("dx/check.toml is already here"));
	}
}

#[test]
fn init_never_leaves_two_settings() {
	let project = Project::new(&[("a.toml", "a = 1\n")]);
	let init = with_variable(&project, MOVED, &["init"]);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(!project.root().join("check.toml").exists());
	assert_eq!(
		with_variable(&project, MOVED, &["--full"]).code,
		Some(0_i32)
	);
	fs::remove_file(project.root().join(MOVED)).expect("not removed");
	project.write("check.toml", SETTING);
	let refused = with_variable(&project, MOVED, &["init"]);
	assert!(refused.error.contains("error: check.toml is already here"));
}
