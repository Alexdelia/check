use std::path::Path;

use crate::Policy::TrailingSpace;
use crate::test_support::{assert_accepted, report};

fn repaired(path: &str, content: &str) -> Option<String> {
	TrailingSpace
		.repair(Path::new(path), content.as_bytes())
		.map(|clean| String::from_utf8(clean).unwrap())
}

#[test]
fn trailing_space_points_at_the_first_one_of_each_line() {
	assert_eq!(
		report(&TrailingSpace, "a.rs", "a \nb\n\u{e9}\t \r\n  \nc "),
		[
			"1:2: trailing space",
			"3:2: trailing space",
			"4:1: trailing space",
			"5:2: trailing space"
		]
	);
}

#[test]
fn trailing_space_removes_it_and_keeps_the_line_ending() {
	assert_eq!(
		repaired("a.rs", "a \nb\n c\t \r\n  \nd ").unwrap(),
		"a\nb\n c\r\n\nd"
	);
	assert_eq!(repaired("a.rs", "a \r \n").unwrap(), "a\n");
	assert_eq!(repaired("a.rs", "a \r\r\n").unwrap(), "a\r\n");
}

#[test]
fn trailing_space_accepts_a_clean_or_binary_content() {
	for content in ["", "a\n", " a b\n\n", "a\r\n", "a\r\r\n", "a"] {
		assert_accepted(&TrailingSpace, "a.rs", &[content]);
		assert_eq!(repaired("a.rs", content), None);
	}
	assert_accepted(&TrailingSpace, "a.png", &["\0 \n"]);
	assert_eq!(repaired("a.png", "\0 \n"), None);
}

#[test]
fn trailing_space_keeps_a_markdown_line_break() {
	assert_accepted(&TrailingSpace, "a.md", &["a  \nb\n", "a  \r\nb\n"]);
	assert_eq!(repaired("a.md", "a  \nb\n"), None);
	assert_eq!(repaired("a.rs", "a  \nb\n").unwrap(), "a\nb\n");
	assert_eq!(
		report(&TrailingSpace, "a.md", "a \nb   \nc\t\n"),
		[
			"1:2: trailing space",
			"2:2: trailing space",
			"3:2: trailing space"
		]
	);
}

#[test]
fn trailing_space_repair_keeps_the_markdown_rendering() {
	assert_eq!(
		repaired("a.md", "a \nb    \nc\t\nd\t  \n   \n").unwrap(),
		"a\nb  \nc\nd  \n\n"
	);
}
