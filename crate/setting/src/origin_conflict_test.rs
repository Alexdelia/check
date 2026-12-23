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
			"[check.x]\nenable = false\n[check.own]\nformat = [\"y\"]\n",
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
