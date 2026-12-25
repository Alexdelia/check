use std::path::Path;

use crate::FILE_NAME;
use crate::test_support::sample_load::{failure, load_repository, only_check, project, shown};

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
fn recorded_input_starts_with_every_file() {
	let recorded = only_check("[check.x]\ncommand = [\"x\"]\ninput = \"recorded\"\n");
	let listed = only_check("[check.x]\ncommand = [\"x\"]\n");
	assert!(recorded.recorded && !listed.recorded);
	assert!(recorded.input.as_ref().unwrap().selects(Path::new("a/b")));
	assert_ne!(recorded.definition(), listed.definition());
}

#[test]
fn recorded_input_is_refused_where_it_cannot_be_known() {
	insta::assert_snapshot!(
		[
			"[check.x]\ncommand = [\"x\"]\ninput = \"record\"\n",
			"[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = \"recorded\"\n",
			"[check.x]\nformat = [\"x\"]\ninput = \"recorded\"\n",
			"[check.x]\ncommand = [\"x\"]\nnetwork = true\ninput = \"recorded\"\n",
			"[check.x]\ncommand = [\"x\"]\nmarker = \"a\"\ninput = \"recorded\"\n",
			"[check.x]\ncommand = [\"x\"]\nexclude = [\"a\"]\ninput = \"recorded\"\n",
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
