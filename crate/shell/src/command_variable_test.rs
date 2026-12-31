use std::ffi::OsStr;

use crate::is_of_program;

#[test]
fn variable_that_begins_with_the_name_of_the_program_is_its_own() {
	let is_given = |program: &str, name: &str| is_of_program(program, OsStr::new(name));

	assert!(is_given("mise", "MISE_DATA_DIR"));
	assert!(is_given("/opt/my-tool/bin/my-tool", "MY_TOOL_HOME"));
	assert!(!is_given("mise", "MISERY"));
	assert!(!is_given("mise", "MISE_SHELL"));
	assert!(!is_given("direnv", "DIRENV_DIFF"));
	assert!(!is_given("mise", "SECRET_TOKEN"));
	assert!(!is_given("..", "_"));
}
