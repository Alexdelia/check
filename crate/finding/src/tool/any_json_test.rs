use crate::Parser;
use crate::test_support::{parse_stdout, sample, view};

fn read(text: &str) -> Vec<String> {
	view(&parse_stdout(&Parser::Json, text.as_bytes()))
}

#[test]
fn path_is_inherited_from_the_key_around() {
	assert_eq!(
		view(&parse_stdout(&Parser::Json, sample::LYCHEE_JSON)),
		[
			"error t.md:5:5 file:///repo/none.md: File not found. Check if file exists and path is correct [-]"
		]
	);
}

#[test]
fn path_is_inherited_from_the_object_around_in_any_order() {
	let after = r#"[{"messages": [{"line": 3, "column": 4, "ruleId": "no-x", "severity": "warning", "message": "odd"}], "filePath": "/repo/a.py"}]"#;
	assert_eq!(read(after), ["warning /repo/a.py:3:4 odd [no-x]"]);
}

#[test]
fn position_with_a_character_counts_from_zero() {
	let text = r#"{"file": "a.py", "severity": "error", "message": "no", "rule": "r", "range": {"start": {"line": 6, "character": 11}, "end": {"line": 6, "character": 16}}}"#;
	assert_eq!(read(text), ["error a.py:7:12 no [r]"]);
}

#[test]
fn code_that_is_a_quote_is_no_rule() {
	let text = r#"{"results": [{"code": "1 import os\n", "col_offset": 0, "filename": "./a.py", "issue_severity": "LOW", "issue_text": "think", "line_number": 2, "test_id": "B404"}]}"#;
	assert_eq!(read(text), ["info ./a.py:2 think [B404]"]);
}

#[test]
fn object_without_a_path_is_told_without_one() {
	for text in [
		r#"{"message": "odd", "line": 1}"#,
		r#"{"name": "rule", "message": "odd", "line": 1}"#,
		r#"{"file": "<stdin>", "message": "odd", "line": 1}"#,
	] {
		assert_eq!(read(text), ["error  odd [-]"], "{text}");
	}
}

#[test]
fn object_with_a_path_and_half_a_finding_is_told() {
	assert_eq!(
		read(r#"{"file": "a.py", "message": "odd"}"#),
		["error a.py odd [-]"]
	);
	assert_eq!(
		read(r#"{"file": "a.py", "line": 1}"#),
		["error a.py:1 reported [-]"]
	);
}

#[test]
fn deep_document_is_refused_without_a_crash() {
	let deep = "[".repeat(100_000);
	let parsed = parse_stdout(&Parser::Json, deep.as_bytes());
	assert!(parsed.refusal.is_some());
	assert_eq!(parsed.text, deep);
}

#[test]
fn message_in_an_object_below_the_path_is_told() {
	assert_eq!(
		view(&parse_stdout(&Parser::Json, sample::SEMGREP_JSON)),
		[
			"error src/a.py:6:12 eval is dangerous [tool.no-eval]",
			"error src/b.py:2:12 eval is dangerous [tool.no-eval]",
		]
	);
	assert_eq!(
		read(
			r#"[{"error": {"code": "D2", "message": "unused"}, "location": {"file": "a.toml", "line": null}}]"#
		),
		["error a.toml unused [D2]"]
	);
	assert_eq!(
		read(
			r#"{"code": "x", "message": "odd", "severity": "Warning", "primary_label": {"filename": "a.lua", "span": {"start": 6, "start_line": 0, "start_column": 6}}}"#
		),
		["warning a.lua:1:7 odd [x]"]
	);
}

#[test]
fn line_with_a_longer_key_is_read() {
	let shown = view(&parse_stdout(&Parser::Json, sample::SQLFLUFF_JSON));
	assert_eq!(
		shown.first().map(String::as_str),
		Some(
			"error sql/q.sql:1:1 Select targets should be on a new line unless there is only one select target [LT09]"
		)
	);
	assert_eq!(shown.len(), 5, "{shown:#?}");
}
