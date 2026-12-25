use crate::FILE_NAME;
use crate::test_support::sample_load::{failure, failure_of, only_check};

#[test]
fn variable_decided_by_check_is_refused_with_its_place() {
	for (name, word) in [
		("CARGO_BUILD_JOBS", "'slot'"),
		("CARGO_TARGET_DIR", "its own target folder"),
		("CHECK_WRAPPER_PATH", "only the package"),
		("PATH", "program = [\"x\"]"),
		("TEMP", "{tmp}"),
		("TEMPDIR", "{tmp}"),
		("TMP", "{tmp}"),
		("TMPDIR", "{tmp}"),
	] {
		let shown = failure(&format!(
			"[check.x]\ncommand = [\"x\"]\n[check.x.env]\nA = \"1\"\n{name} = \"b\"\n"
		));
		let (error, help) = shown.split_once("\n  help: remove it, ").unwrap();
		assert_eq!(
			error,
			format!("check.toml:5:1: '{name}' cannot be set in 'env', check decides its value")
		);
		assert!(help.contains(word), "{name}: {help}");
	}
}

#[test]
fn refusal_names_the_extended_file_that_holds_the_variable() {
	let shown = failure_of(&[
		(FILE_NAME, "extend = [\"a.toml\"]"),
		(
			"a.toml",
			"[check.x]\ncommand = [\"x\"]\nenv = { PATH = \"b\" }",
		),
	]);
	assert!(
		shown.starts_with("a.toml:3:9: 'PATH' cannot be set"),
		"{shown}"
	);
}

#[test]
fn variable_with_a_close_name_is_kept() {
	let check = only_check(
		"[check.x]\ncommand = [\"x\"]\n\
		env = { HOME = \"{tmp}\", MY_PATH = \"a\", TMPDIR_NAME = \"b\", path = \"c\" }\n",
	);
	let name_list: Vec<&str> = check.env_map.keys().map(String::as_str).collect();
	assert_eq!(name_list, ["HOME", "MY_PATH", "TMPDIR_NAME", "path"]);
}
