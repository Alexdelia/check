use crate::key_path::key_path;

const TEXT: &str = "preset = [\"typos\", \"gone\"]\n\n[check.shellcheck]\narguments = [\"--x\"]\n\n[check.typos.env]\nLANG = 1\n";

#[test]
fn place_in_a_generated_file_is_the_path_of_its_key() {
	let path_of = |text: &str| key_path(TEXT, TEXT.find(text).unwrap()).unwrap();

	assert_eq!(path_of("preset"), "preset");
	assert_eq!(path_of("\"gone\""), "preset");
	assert_eq!(path_of("shellcheck]"), "check.shellcheck");
	assert_eq!(path_of("arguments"), "check.shellcheck.arguments");
	assert_eq!(path_of("[\"--x\"]"), "check.shellcheck.arguments");
	assert_eq!(path_of("LANG"), "check.typos.env.LANG");
	assert_eq!(path_of("1\n"), "check.typos.env.LANG");
	assert_eq!(key_path("", 0), None);
}
