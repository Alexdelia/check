use std::fmt::Write as _;

use crate::{YamlError, document_list};

const TOO_MUCH: &str = "names and keys repeat more than 1 million values";

fn error_of(text: &str) -> YamlError {
	document_list(text).expect_err(text)
}

fn place_of(text: &str) -> (u32, u32) {
	let error = error_of(text);
	(error.line, error.column)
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
	assert_eq!(error.message, TOO_MUCH);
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
fn names_inside_of_names_are_refused_before_they_fill_the_memory() {
	let open: String = (1_u32..=250).fold(String::new(), |mut open, level| {
		write!(open, "&a{level} [").unwrap();
		open
	});
	let whole = |count: usize| {
		format!(
			"a: {open}{list}{close}\n",
			close = "]".repeat(250),
			list = vec!["x"; count].join(",")
		)
	};
	assert_eq!(document_list(&whole(1_000)).unwrap().len(), 1);
	assert_eq!(error_of(&whole(10_000)).message, TOO_MUCH);
}

#[test]
fn long_text_weighs_more_than_1_value() {
	let text = |size: usize| {
		format!(
			"a: &a {long}\nb: [{list}]\n",
			list = vec!["*a"; 10_000].join(","),
			long = "x".repeat(size)
		)
	};
	assert_eq!(document_list(&text(60)).unwrap().len(), 1);
	assert_eq!(error_of(&text(10_000)).message, TOO_MUCH);
}

#[test]
fn map_inside_of_a_key_is_refused_before_it_fills_the_memory() {
	let whole = |count: usize| {
		format!(
			"{open}a: b{close}}}\n",
			close = "}: c".repeat(count),
			open = "{".repeat(count.saturating_add(1))
		)
	};
	assert_eq!(document_list(&whole(3)).unwrap().len(), 1);
	assert_eq!(error_of(&whole(40)).message, TOO_MUCH);
}
