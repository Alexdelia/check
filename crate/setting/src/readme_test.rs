use std::fmt::Write as _;

use crate::FILE_NAME;
use crate::key::{Key, KeyPlace};
use crate::key_list::KEY_LIST;
use crate::test_support::sample_load::load_repository;

const README: &str = include_str!("../../../README.md");

fn row(key: &Key, before: &str) -> String {
	let name = format!("| `{before}{name}` |", name = key.name);
	let text = key.text.replace('|', "\\|");
	if let KeyPlace::Option(preset_list) = key.place {
		return format!(
			"{name} `{preset}` | {text} |",
			preset = preset_list.join("`, `")
		);
	}
	format!("{name} {text} |")
}

fn table(head: &str, is_wanted: impl Fn(&Key) -> bool, before: &str) -> String {
	let mut text = head.to_owned();
	for key in KEY_LIST.iter().filter(|key| is_wanted(key)) {
		write!(text, "\n{row}", row = row(key, before)).unwrap();
	}
	text
}

fn assert_told(table: &str) {
	assert!(
		README.contains(&format!("{table}\n\n")),
		"README.md lacks:\n{table}"
	);
}

#[test]
fn readme_says_what_the_key_table_says() {
	let root = table(
		"| key at the top | meaning |\n|---|---|",
		|key| key.place == KeyPlace::Root,
		"",
	);
	assert_told(&table(&root, |key| key.place == KeyPlace::Hook, "hook."));
	assert_told(&table(
		"| key of a check | meaning |\n|---|---|",
		Key::is_of_check,
		"",
	));
	assert_told(&table(
		"| key of 1 preset | preset | meaning |\n|---|---|---|",
		Key::is_an_option,
		"",
	));
	assert_told(&table(
		"| key of `[shell]` | meaning |\n|---|---|",
		|key| key.place == KeyPlace::Shell,
		"",
	));
}

#[test]
fn sample_of_the_readme_is_accepted() {
	let (_, after) = README.split_once("## check.toml\n\n```toml\n").unwrap();
	let (sample, _) = after.split_once("```").unwrap();

	let project = load_repository(&[(FILE_NAME, sample)]).unwrap();

	assert!(project.check_list.len() > 5);
	assert!(
		project.warning_list.is_empty(),
		"{list:?}",
		list = project.warning_list
	);
}
