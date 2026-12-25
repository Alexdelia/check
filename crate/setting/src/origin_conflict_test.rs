use crate::FILE_NAME;
use crate::test_support::sample_load::{failure_of, load_list};

const SHARED: &str = "/store/s.toml";

fn conflict(own: &str, shared: &str) -> String {
	failure_of(&[
		(FILE_NAME, &format!("extend = [\"{SHARED}\"]\n{own}")),
		(SHARED, shared),
	])
}

fn name_list(own: &str, shared: &str) -> Vec<String> {
	load_list(&[
		(FILE_NAME, &format!("extend = [\"{SHARED}\"]\n{own}")),
		(SHARED, shared),
	])
	.unwrap()
	.check_list
	.into_iter()
	.map(|check| check.name)
	.collect()
}

#[test]
fn conflict_between_2_files_names_the_other_place() {
	insta::assert_snapshot!(
		[
			conflict(
				"[check.x]\nformat = [\"y\"]\n",
				"\n[check.x]\ncommand = [\"x\"]\n"
			),
			conflict(
				"[check.x]\ncommand = [\"y\"]\n",
				"\n[check.x]\nformat = [\"x\"]\n"
			),
			conflict(
				"[check.tidy]\ncommand = [\"y\"]\n",
				"\npreset = [\"tidy\"]\n"
			),
			conflict(
				"preset = [\"newline\", \"tidy\"]\n",
				"\n[check.tidy]\ncommand = [\"y\"]\n"
			),
		]
		.join("\n\n")
	);
}

#[test]
fn advice_of_a_conflict_between_2_files_loads() {
	assert_eq!(
		name_list(
			"[check.x]\nenable = false\n[check.own]\nformat = [\"y\"]\ninput = []\n",
			"[check.x]\ncommand = [\"x\"]\n"
		),
		["own"]
	);
	assert_eq!(
		name_list(
			"[check.tidy]\nenable = false\n[check.own]\ncommand = [\"y\"]\n",
			"preset = [\"tidy\"]\n"
		),
		["own"]
	);
	assert_eq!(
		name_list(
			"[check.own]\npreset = \"tidy\"\n",
			"[check.tidy]\ncommand = [\"y\"]\n"
		),
		["tidy", "own"]
	);
}

#[test]
fn later_of_2_extended_files_is_the_one_to_change() {
	let own = "extend = [\"a.toml\", \"b.toml\"]\npreset = [\"tidy\"]\n";
	assert_eq!(
		failure_of(&[
			(FILE_NAME, own),
			("a.toml", "[check.x]\nformat = [\"x\"]\n"),
			("b.toml", "[check.x]\ncommand = [\"x\"]\n"),
		]),
		"b.toml:2:1: check 'x' has both 'command' and 'format'\n  help: 'format' is given in a.toml:2, give this check another name, 'enable = false' under [check.x] drops the other"
	);
	assert_eq!(
		failure_of(&[
			(FILE_NAME, own),
			("a.toml", "preset = [\"tidy\"]\n"),
			("b.toml", "[check.tidy]\ncommand = [\"x\"]\n"),
		]),
		"check.toml:2:11: 'tidy' is in the list 'preset', its table cannot give 'command'\n  help: 'command' is given in b.toml:2, take 'tidy' out of this list, a table with another name can give preset = \"tidy\""
	);
}
