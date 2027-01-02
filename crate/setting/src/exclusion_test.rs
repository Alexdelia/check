use std::path::Path;

use crate::Check;
use crate::test_support::sample_load::only_check;

fn left_out<'name>(check: &Check, name_list: &[&'name str]) -> Vec<&'name str> {
	name_list
		.iter()
		.copied()
		.filter(|name| {
			check
				.exclude_list
				.iter()
				.any(|exclude| exclude.excludes(Path::new(name)))
		})
		.collect()
}

#[test]
fn check_leaves_out_what_its_user_took_away() {
	let own = only_check(concat!(
		"[check.x]\n",
		"command = [\"x\"]\n",
		"file = [\"*.sh\", \"!raw.sh\"]\n",
		"input = [\"lib/**\", \"!lib/made/**\"]\n",
		"exclude = [\"old/**\", \"!old/kept.sh\"]\n",
	));

	assert_eq!(
		left_out(
			&own,
			&[
				"a.sh",
				"b/raw.sh",
				"lib/a",
				"lib/made/a",
				"old/a.sh",
				"old/kept.sh"
			]
		),
		["b/raw.sh", "lib/made/a", "old/a.sh"]
	);
}

#[test]
fn check_by_folder_leaves_out_only_what_its_input_takes_away() {
	let folder = only_check(concat!(
		"[check.x]\n",
		"command = [\"x\"]\n",
		"marker = \"app.toml\"\n",
		"input = [\"**\", \"!one/log\"]\n",
		"exclude = [\"one/gen/\", \"two/\"]\n",
	));

	assert_eq!(
		left_out(&folder, &["one/gen/a", "one/log", "two/a"]),
		["one/log"]
	);
}

#[test]
fn file_that_a_preset_takes_away_is_not_left_out() {
	let preset = only_check("[check.shell-lint]\nexclude = [\"old/**\"]\n");

	assert_eq!(
		left_out(&preset, &["a.generated.sh", "old/a.sh"]),
		["old/a.sh"]
	);
}
