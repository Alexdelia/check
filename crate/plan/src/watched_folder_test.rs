use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::planned;

const FILE_LIST: [(&str, &str); 4] = [
	("a.txt", ""),
	("part/a.txt", ""),
	("part/deep/a.txt", ""),
	("other/a.md", ""),
];

fn watched(setting: &str) -> Vec<String> {
	let bench = Bench::new(setting, &FILE_LIST);
	let plan = bench.plan();
	let listing = bench.listing();
	planned(&plan, "a")
		.watched_folder_set(&bench.view(&listing))
		.unwrap()
		.iter()
		.map(|folder| folder.display().to_string())
		.collect()
}

fn watched_by_input(input: &str) -> Vec<String> {
	watched(&format!(
		"[check.a]\ncommand = [\"x\"]\nmarker = \"a.md\"\ninput = {input}\n"
	))
}

#[test]
fn folder_that_can_hold_an_input_is_watched_and_no_other() {
	for (input, expected) in [
		("[\"*.txt\"]", ["", "other", "part", "part/deep"].as_slice()),
		("[\"**\"]", &["", "other", "part", "part/deep"]),
		(
			"[\"a.txt\", \"!part/**\"]",
			&["", "other", "part", "part/deep"],
		),
		("[\"/a.txt\"]", &[""]),
		("[\"/*.txt\"]", &[""]),
		("[\"/part\"]", &["", "part", "part/deep"]),
		("[\"part/*.txt\"]", &["part"]),
		("[\"part/**\"]", &["part", "part/deep"]),
		("[\"part/**/*.txt\"]", &["part", "part/deep"]),
		("[\"part/d*/a.txt\"]", &["part", "part/deep"]),
		("[\"part/none/far/*.txt\"]", &["part"]),
	] {
		assert_eq!(watched_by_input(input), expected, "{input}");
	}
}

#[test]
fn project_that_may_read_anything_is_watched_whole() {
	assert_eq!(
		watched("[check.a]\ncommand = [\"x\"]\ninput = [\"/a.txt\"]\n"),
		["", "other", "part", "part/deep"]
	);
}

#[test]
fn check_of_single_files_watches_only_what_all_of_them_need() {
	let start = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\n";

	assert_eq!(watched(&format!("{start}input = []\n")), [""; 0]);
	assert_eq!(
		watched(&format!("{start}input = [\"other/rule.cfg\"]\n")),
		["other"]
	);
}

#[test]
fn folder_that_a_tool_searches_for_its_configuration_is_watched() {
	let bench = Bench::new(
		"[check.shellcheck]\npreset = \"shellcheck\"\n",
		&[("part/a.sh", "echo\n"), ("other/a.md", "")],
	);
	let plan = bench.plan();
	let listing = bench.listing();

	assert_eq!(
		planned(&plan, "shellcheck")
			.watched_folder_set(&bench.view(&listing))
			.unwrap(),
		BTreeSet::from(["", "part"].map(PathBuf::from))
	);
}
