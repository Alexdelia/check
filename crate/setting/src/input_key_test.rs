use std::path::Path;

use crate::test_support::sample_load::{failure, load_repository, only_check, project, shown};
use crate::{FILE_NAME, Promise};

fn failure_in(file_list: &[&str], setting: &str) -> String {
	let mut content_list = vec![(FILE_NAME, setting)];
	content_list.extend(file_list.iter().map(|&path| (path, "")));
	shown(&load_repository(&content_list).unwrap_err())
}

#[test]
fn check_that_judges_file_by_file_names_what_else_it_reads() {
	insta::assert_snapshot!(
		[
			failure("[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\n"),
			failure("[check.x]\nformat = [\"x\"]\n"),
			failure_in(
				&[
					".prettierrc",
					"prettier.config.js",
					"a.js",
					"web/.prettierrc"
				],
				"[check.x]\nformat = [\"/bin/prettier\"]\n",
			),
		]
		.join("\n")
	);
	assert!(
		only_check("[check.x]\nformat = [\"x\"]\ninput = []\n")
			.input
			.is_none()
	);
	assert!(only_check("[check.x]\ncommand = [\"x\"]\n").input.is_some());
}

#[test]
fn check_turned_off_needs_no_input() {
	let off = "[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\nenable = false\n";
	assert!(project(off).check_list.is_empty());
}

#[test]
fn input_of_a_command_that_judges_the_project_adds_and_takes_away() {
	let check = only_check(
		"[check.x]\ncommand = [\"x\"]\ninput = [\"own/\", \"!log/\", \"!~/.tool/count\"]\n",
	);
	let plain = only_check("[check.x]\ncommand = [\"x\"]\n");
	assert!(check.recorded && plain.recorded);
	let is_read = |path: &str| check.input.as_ref().unwrap().selects(Path::new(path));
	assert!(is_read("a/b") && is_read("own/a") && !is_read("log/a"));
	let counted = check.counted.as_ref().unwrap();
	assert!(counted.selects(Path::new("own/a")) && !counted.selects(Path::new("a/b")));
	assert!(plain.counted.is_none());
	let left_out = &check.left_out;
	assert!(left_out.takes_from_project(Path::new("a/log/b"), false));
	assert!(!left_out.takes_from_project(Path::new(".tool/count"), false));
	assert!(left_out.takes_from_home(Path::new(".tool/count"), false));
	assert!(!left_out.takes_from_home(Path::new("a/log/b"), false));
	let changed = "[check.x]\ncommand = [\"x\"]\ninput = [\"!~/.tool/count\"]\n";
	assert_ne!(plain.definition(), only_check(changed).definition());
}

#[test]
fn check_with_a_result_per_folder_or_file_is_not_recorded() {
	for more in ["marker = \"m\"", "file = [\"*\"]\ninput = []"] {
		assert!(!only_check(&format!("[check.x]\ncommand = [\"x\"]\n{more}\n")).recorded);
	}
	let narrow = only_check("[check.x]\ncommand = [\"x\"]\nmarker = \"m\"\ninput = [\"*.nix\"]\n");
	assert!(!narrow.input.unwrap().selects(Path::new("a/b")));
	assert!(!only_check("[check.suite]\n").recorded);
}

#[test]
fn recorded_input_is_the_default_and_told_once() {
	let told = project(
		"[check.x]\ncommand = [\"x\"]\nnetwork = true\nexclude = [\"a\"]\ninput = \"recorded\"\n",
	);
	assert_eq!(
		told.warning_list,
		[
			"check.toml:4: check.x: 'exclude' does nothing here, the command is given no files: input = [\"!a\"] says which do not count",
			"check.toml:5: check.x: input = \"recorded\" is the default now, take it out"
		]
	);
	let named = only_check("[check.x]\ncommand = [\"x\"]\ninput = \"recorded\"\n");
	let plain = only_check("[check.x]\ncommand = [\"x\"]\n");
	assert_eq!(named.definition(), plain.definition());
}

#[test]
fn promise_is_an_explicit_true_or_a_duration() {
	let promised = |line: &str| {
		only_check(&format!("[check.x]\ncommand = [\"x\"]\n{line}\n")).promise == Promise::Given
	};
	assert!(!promised("") && !promised("cache = false") && !promised("input = [\"a\"]"));
	assert!(promised("cache = true") && promised("cache = \"24h\"") && promised("network = true"));
}

#[test]
fn recorded_input_is_refused_where_it_cannot_be_known() {
	insta::assert_snapshot!(
		[
			"[check.x]\ncommand = [\"x\"]\ninput = \"record\"\n",
			"[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = \"recorded\"\n",
			"[check.x]\nformat = [\"x\"]\ninput = \"recorded\"\n",
			"[check.x]\ncommand = [\"x\"]\nmarker = \"a\"\ninput = \"recorded\"\n",
			"[check.suite]\ninput = \"recorded\"\n",
			"[check.shell-lint]\ninput = \"recorded\"\n",
			"[check.x]\ncommand = [\"x\"]\ninput = []\n",
		]
		.map(failure)
		.join("\n")
	);
}

#[test]
fn exclude_of_a_project_preset_tells_the_line_to_write() {
	insta::assert_snapshot!(
		[
			"[check.suite]\nexclude = [\"vendor/**\", \"!vendor/own/**\"]\n",
			"[check.web]\nexclude = [\"vendor/**\"]\n",
		]
		.map(failure)
		.join("\n")
	);
}
