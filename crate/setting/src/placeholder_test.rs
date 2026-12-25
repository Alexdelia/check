use crate::test_support::sample_load::{command_of, failure, only_check};

#[test]
fn folder_of_a_run_is_filled_in_the_environment_only() {
	let check = only_check(
		"[check.x]\ncommand = [\"x\", \"{root}\", \"{word}\"]\n\
		env = { A = \"{tmp}/a\", B = \"{root}:{word}\" }\n",
	);
	assert_eq!(check.env_map["A"], "{tmp}/a");
	assert_eq!(check.env_map["B"], "{root}:{word}");
	assert_eq!(command_of(check).argv, ["x", "{root}", "{word}"]);
	assert_eq!(
		failure("[check.x]\ncommand = [\"x\", \"--out={tmp}/a\"]\n"),
		"check.toml:2:17: '{tmp}' is only filled in the values of 'env'\n  help: give the folder \
		through a variable: env = { TMPDIR = \"{tmp}\" }"
	);
	for setting in [
		"[check.x]\ncommand = [\"x\"]\nfix = [\"x\", \"{tmp}\"]\n",
		"[check.x]\nformat = [\"x\", \"{tmp}\"]\ninput = []\n",
		"[check.x]\ncommand = [\"x\"]\nvariant = [[\"{tmp}\"]]\n",
		"[check.shell-lint]\nargument = [\"{tmp}\"]\n",
	] {
		assert!(
			failure(setting).contains("'{tmp}' is only filled"),
			"{setting}"
		);
	}
}

#[test]
fn misspelled_placeholder_is_corrected() {
	assert_eq!(
		failure("[check.x]\ncommand = [\"x\", \"{files}\"]\n"),
		"check.toml:2:17: unknown placeholder '{files}'\n  help: did you mean '{file}'?"
	);
}
