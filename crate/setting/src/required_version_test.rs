use std::path::PathBuf;

use crate::required_version::verify_version;
use crate::source::Source;
use crate::test_support::sample_load::{failure, failure_of, project, shown};
use crate::{FILE_NAME, SettingError};

fn verified(main: &str, extended_list: &[&str], running: &str) -> Result<(), SettingError> {
	let source = |name: &str, text: &str| Source::new(PathBuf::from(name), 0, text.to_owned());
	let main_source = source(FILE_NAME, main);
	let extended: Vec<Source> = extended_list
		.iter()
		.map(|text| source("a.toml", text))
		.collect();
	verify_version((&main_source, &main_source.document()?), &extended, running)
}

fn refused(main: &str, extended_list: &[&str], running: &str) -> String {
	shown(&verified(main, extended_list, running).unwrap_err())
}

#[test]
fn version_is_compared_by_number() {
	for (needed, running) in [
		("0.2.0", "0.2.0"),
		("0.2", "0.2.0"),
		("0", "0.0.1"),
		("0.9.0", "0.10.0"),
		("0.9.9", "1.0.0"),
		("1.2.3", "1.2.3-dev+4"),
	] {
		let text = format!("minimum_version = \"{needed}\"\n");
		assert_eq!(verified(&text, &[], running), Ok(()), "{needed} {running}");
	}
	for (needed, running) in [
		("0.2.0", "0.1.9"),
		("0.2", "0.1.9"),
		("0.10.0", "0.9.0"),
		("1", "0.99.99"),
	] {
		let text = format!("minimum_version = \"{needed}\"\n");
		assert!(verified(&text, &[], running).is_err(), "{needed} {running}");
	}
}

#[test]
fn newer_version_is_told_at_its_place_before_anything_else() {
	assert_eq!(
		failure("minimum_version = \"99.0.0\"\npreset = [\"zzzzzz\"]\nzzzzzz = 1\n"),
		concat!(
			"check.toml:1:19: check 99.0.0 or newer is needed, <version> is running\n",
			"  help: nix profile upgrade check",
		)
	);
	assert_eq!(
		failure("minimum_version = \"99.0.0\"\n[shell]\nnix = true\nnewer = 1\n"),
		concat!(
			"check.toml:1:19: check 99.0.0 or newer is needed, <version> is running\n",
			"  help: nix flake update check",
		)
	);
	assert_eq!(
		failure("minimum_version = \"99.0.0\"\nextend = [\"absent.toml\"]\n"),
		concat!(
			"check.toml:1:19: check 99.0.0 or newer is needed, <version> is running\n",
			"  help: nix profile upgrade check",
		)
	);
}

#[test]
fn largest_version_of_every_file_counts() {
	let main = "minimum_version = \"0.3.0\"\n";
	assert!(
		refused(main, &["minimum_version = \"0.4.0\"\n"], "0.1.0")
			.starts_with("a.toml:1:19: check 0.4.0")
	);
	assert!(
		refused(main, &["minimum_version = \"0.2.0\"\n"], "0.1.0")
			.starts_with("check.toml:1:19: check 0.3.0")
	);
	assert_eq!(
		failure_of(&[
			(FILE_NAME, "extend = [\"a.toml\"]\n"),
			("a.toml", "zzzzzz = 1\nminimum_version = \"99.0.0\"\n"),
		]),
		concat!(
			"a.toml:2:19: check 99.0.0 or newer is needed, <version> is running\n",
			"  help: nix profile upgrade check",
		)
	);
}

#[test]
fn extended_file_that_is_no_toml_is_told_as_such() {
	let failure = failure_of(&[
		(FILE_NAME, "extend = [\"a.toml\"]\n"),
		("a.toml", "minimum_version = \n"),
	]);

	assert!(failure.starts_with("a.toml:1:"), "{failure}");
	assert!(failure.contains("invalid toml"), "{failure}");
}

#[test]
fn value_that_is_no_version_is_refused() {
	for value in [
		"",
		"1.2.3.4",
		"1.x",
		">=1",
		"1.",
		"-1",
		"99999999999999999999",
	] {
		assert_eq!(
			failure(&format!("minimum_version = \"{value}\"\n")),
			format!(
				"check.toml:1:19: key 'minimum_version' holds '{value}', not a version such as '0.2.0'"
			)
		);
	}
	assert_eq!(
		failure("minimum_version = 0.2\n"),
		"check.toml:1:19: key 'minimum_version' must be a version such as '0.2.0', not a decimal number"
	);
}

#[test]
fn version_that_runs_changes_nothing() {
	let setting = "minimum_version = \"0.0.1\"\npreset = [\"newline\"]\n";

	assert_eq!(project(setting).check_list.len(), 1);
}
