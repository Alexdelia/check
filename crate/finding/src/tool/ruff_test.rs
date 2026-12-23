use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, sample, view};

#[test]
fn violation_comes_with_its_fix() {
	let parsed = parse_stdout(&Parser::Ruff, sample::RUFF_JSON);
	assert_eq!(
		view(&parsed),
		[
			"error /repo/bad.py:1:8 `os` imported but unused [F401]\nRemove unused import: `os`: delete 1:1-2:1",
			"error /repo/bad.py:2:8 `sys` imported but unused [F401]\nRemove unused import: `sys`: delete 2:1-3:1",
			"error /repo/bad.py:5:9 Comparison to `None` should be `cond is None` [E711]\nReplace with `cond is None`: replace 5:4-5:13 with `x is None`",
		]
	);
	assert!(!parsed.text.contains("noqa_row"));
}

#[test]
fn syntax_error_of_every_version_is_read() {
	let stdout = br#"[{"code":null,"filename":"-","fix":null,"location":{"column":7,"row":1},"message":"SyntaxError: Expected `)`"},
{"code":"D1","filename":"a.py","fix":null,"location":null,"message":"odd","severity":"warning"}]"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Ruff, stdout)),
		[
			"error  SyntaxError: Expected `)` [-]",
			"warning a.py odd [D1]"
		]
	);
}

#[test]
fn clean_run_and_broken_configuration() {
	let stderr = b"ruff failed\n  Cause: Failed to parse /repo/ruff.toml\n";
	let parsed = parse_both(&Parser::Ruff, b"[]", stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(
		parsed.text,
		"ruff failed\n  Cause: Failed to parse /repo/ruff.toml"
	);
}
