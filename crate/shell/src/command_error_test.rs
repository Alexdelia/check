use std::path::Path;

use capture::Captured;

use crate::command_error::{command_error, command_name};

fn message(code: Option<i32>, stderr: &str) -> String {
	let captured = Captured {
		code,
		stderr: stderr.as_bytes().to_vec(),
		stdout: Vec::new(),
	};
	let word_list = ["mise", "exec", "--"].map(str::to_owned);
	command_error(&captured, &word_list, Path::new("/r")).message
}

#[test]
fn reason_is_the_line_of_the_tool_that_names_the_error() {
	for (code, stderr, expected) in [
		(
			Some(1_i32),
			"direnv: loading\ndirenv: error /r/.envrc is blocked. Run `direnv allow`\n",
			"direnv: error .envrc is blocked. Run `direnv allow`",
		),
		(
			Some(1_i32),
			"mise ERROR Config files are not trusted.\nTrust them with `mise trust`.\n",
			"mise ERROR Config files are not trusted.",
		),
		(Some(2_i32), "first\nno such thing\n\n", "no such thing"),
		(
			Some(1_i32),
			"\x1b[31mdirenv: error /r/.envrc is blocked\x1b[0m\n",
			"direnv: error .envrc is blocked",
		),
		(Some(1_i32), "Error: no such env\n", "no such env"),
		(Some(3_i32), "", "mise exec failed with code 3"),
		(None, "error: x", "mise exec was stopped by a signal"),
		(
			Some(0_i32),
			"fine",
			"mise exec ended without starting the program it was given",
		),
	] {
		assert_eq!(message(code, stderr), expected);
	}
	assert_eq!(command_name(&["dx/enter".to_owned()]), "dx/enter");
}
