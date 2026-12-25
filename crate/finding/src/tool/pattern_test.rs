use crate::Parser;
use crate::test_support::{parse_both, view};

fn pattern(text: &str) -> Parser {
	Parser::Pattern(text.to_owned())
}

#[test]
fn every_group_is_used() {
	let parser = pattern(
		r"^(?P<severity>\w+)\|(?P<path>[^|]*)\|(?P<line>\d*)\|(?P<column>\d*)\|(?P<code>\w*)\|(?P<message>.*)$",
	);
	let parsed = parse_both(
		&parser,
		b"warn|a.sql|3|7|L001|bad.\nnoise\n",
		b"huh|b.sql||0||\nx||||\n",
	);
	assert_eq!(
		view(&parsed),
		["warning a.sql:3:7 bad [L001]", "error b.sql reported [-]"]
	);
	assert_eq!(
		parsed.text,
		"warn|a.sql|3|7|L001|bad.\nnoise\nhuh|b.sql||0||\nx||||"
	);
}

#[test]
fn message_or_path_alone_is_enough() {
	assert_eq!(
		view(&parse_both(
			&pattern("^FAIL (?P<message>.+)$"),
			b"FAIL one\n",
			b""
		)),
		["error  one [-]"]
	);
	assert_eq!(
		view(&parse_both(
			&pattern("^FAIL (?P<path>.+)$"),
			b"FAIL caf\xe9\n",
			b""
		)),
		["error caf\u{fffd} reported [-]"]
	);
}

#[test]
fn error_says_why() {
	assert_eq!(Parser::pattern_error("(?P<path>.+): (?P<message>.+)"), None);
	assert_eq!(Parser::pattern_error("(?i)error (?P<path>.+)"), None);
	assert_eq!(
		Parser::pattern_error("(?P<path>.+").as_deref(),
		Some("unclosed group")
	);
	assert_eq!(
		Parser::pattern_error("(?P<line>.+)").as_deref(),
		Some("needs a named group `message` or `path`")
	);
	assert_eq!(
		Parser::pattern_error("(?P<file>.+) (?P<message>.+)").as_deref(),
		Some("unknown group `file`, known: path, line, column, severity, code, message")
	);
}

#[test]
fn invalid_pattern_keeps_the_text() {
	let parsed = parse_both(&pattern("("), b"a\n", b"b\n");
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "a\nb");
}
