use crate::test_support::{assert_accepted, report};
use crate::{Policy, ProhibitedPattern};

fn prohibited(pattern: &str) -> Policy {
	Policy::Pattern(ProhibitedPattern {
		message: None,
		pattern: pattern.to_owned(),
	})
}

#[test]
fn pattern_reports_the_first_match_of_each_line() {
	assert_eq!(
		report(&prohibited("fo+"), "a", "foo foo\nbar\n\u{e9} foo"),
		[
			"1:1: prohibited pattern `fo+`",
			"3:3: prohibited pattern `fo+`"
		]
	);
	assert_accepted(&prohibited("foo"), "a", &["bar\n", ""]);
}

#[test]
fn pattern_uses_the_given_message() {
	let policy = Policy::Pattern(ProhibitedPattern {
		message: Some("use a logger".to_owned()),
		pattern: "print".to_owned(),
	});
	assert_eq!(report(&policy, "a", "print()\n"), ["1:1: use a logger"]);
}

#[test]
fn pattern_anchors_on_each_line_whatever_the_line_ending() {
	for pattern in [
		"^b$",
		r"\Ab\z",
		"(?-m)^b$",
		"(?-m:^b$)",
		r"\bb\b",
		"(?m)^b$",
	] {
		assert_eq!(
			report(&prohibited(pattern), "a", "a\r\nb\r\nc\n"),
			[format!("2:1: prohibited pattern `{pattern}`")]
		);
		assert_eq!(report(&prohibited(pattern), "a", "a\nb").len(), 1);
	}
	assert_eq!(
		report(&prohibited("^$"), "a", "a\n\nb\n"),
		["2:1: prohibited pattern `^$`"]
	);
}

#[test]
fn pattern_never_matches_across_lines() {
	assert_accepted(&prohibited(r"a\s+b"), "a", &["a\nb\n"]);
	assert_accepted(&prohibited("a[^x]b"), "a", &["a\nb\n"]);
}

#[test]
fn pattern_matches_in_a_content_that_is_not_utf8() {
	assert_eq!(report(&prohibited("foo"), "a", b"\xff foo\n").len(), 1);
}

#[test]
fn pattern_reads_a_lone_carriage_return_as_text() {
	assert_eq!(report(&prohibited("a.b"), "a", "a\rb\n").len(), 1);
}

#[test]
fn pattern_that_is_invalid_is_one_finding() {
	assert_eq!(
		report(&prohibited("a("), "a", "b\nc\n"),
		["1: invalid regex: unclosed group"]
	);
}

#[test]
fn pattern_ignores_case_on_demand() {
	assert_eq!(
		report(&prohibited("(?i)h\u{e9}"), "a", "H\u{c9}\n"),
		["1:1: prohibited pattern `(?i)h\u{e9}`"]
	);
}
