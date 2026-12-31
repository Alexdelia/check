use std::fmt::Write as _;

use crate::{YamlError, document_list};

fn error_of(text: &str) -> YamlError {
	document_list(text).expect_err(text)
}

fn place_of(text: &str) -> (u32, u32) {
	let error = error_of(text);
	(error.line, error.column)
}

#[test]
fn what_is_no_yaml_names_its_place() {
	for (text, line) in [
		("a: *lost\n", 1),
		("a: 1\nb: {c: 1\n", 2),
		("a: b: c\n", 1),
		("a: \"b\\.c\"\n", 1),
		("a: 'open\n", 1),
		("a: 1\n    b: 2\n", 2),
		("a: 1\n- b\n", 2),
		("a:\n\t- b\n", 2),
		("a: [b, c\nd: e\n", 2),
		("a: @b\n", 1),
		("a: `b`\n", 1),
		("- a\nb\n", 2),
	] {
		let error = error_of(text);
		assert_eq!(error.line, line, "{text:?}: {error}");
		assert!(error.column > 0, "{text:?}: {error}");
		assert!(!error.message.is_empty(), "{text:?}: {error}");
	}
}

#[test]
fn control_character_is_no_text() {
	for (text, place) in [
		("a: b\u{0}c\n", (1, 5)),
		("a: \"b\u{1}c\"\n", (1, 6)),
		("a: |\n  b\u{7}\n", (2, 3)),
		("# \u{8}\n", (1, 3)),
		("a: 1\nb: c\u{1b}[0m\n", (2, 4)),
		("a: b\u{7f}\n", (1, 4)),
	] {
		assert_eq!(place_of(text), place, "{text:?}");
	}
}

#[test]
fn names_that_repeat_too_much_are_refused() {
	let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
	for level in 1_u32..9 {
		let below = level.saturating_sub(1);
		let name_list = vec![format!("*a{below}"); 10].join(", ");
		writeln!(text, "a{level}: &a{level} [{name_list}]").unwrap();
	}
	let error = error_of(&text);
	assert_eq!(error.message, "names repeat more than 1 million values");
	assert_eq!(error.line, 6, "{error}");
}

#[test]
fn names_that_nest_too_deep_are_refused() {
	let mut text = "a0: &a0 [x]\n".to_owned();
	for level in 1_u32..600 {
		let below = level.saturating_sub(1);
		writeln!(text, "a{level}: &a{level} [*a{below}]").unwrap();
	}
	let error = error_of(&text);
	assert_eq!(error.message, "names nest more than 512 levels");
	assert_eq!(error.line, 511, "{error}");
}

#[test]
fn levels_without_an_end_are_refused() {
	for (open, close) in [("[", "]"), ("{a: ", "}"), ("- ", "")] {
		let whole = |count| format!("{}{}", open.repeat(count), close.repeat(count));
		assert!(document_list(&whole(100)).is_ok(), "{open}");
		assert_eq!(place_of(&whole(100_000)).0, 1, "{open}");
	}
}

#[test]
fn name_inside_of_what_it_marks_is_refused() {
	for text in ["&a [*a]\n", "&a {b: *a}\n", "a: &b\n  c: *b\n"] {
		assert_eq!(
			error_of(text).message,
			"a name cannot stand inside of what it marks",
			"{text:?}"
		);
	}
}

#[test]
fn name_of_another_document_is_not_known() {
	assert_eq!(place_of("a: &b 1\n---\na: *b\n"), (3, 4));
}
