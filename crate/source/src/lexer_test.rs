use crate::lexer::token_list;
use crate::token::Token;

fn literal_list(text: &str) -> Vec<String> {
	token_list(text)
		.iter()
		.filter_map(Token::literal)
		.map(ToOwned::to_owned)
		.collect()
}

fn word_list(text: &str) -> Vec<String> {
	token_list(text)
		.iter()
		.filter_map(Token::word)
		.map(ToOwned::to_owned)
		.collect()
}

#[test]
fn every_kind_of_string_is_read_as_the_program_sees_it() {
	for (text, expected) in [
		(r#""plain""#, "plain"),
		(r#""a\"b""#, "a\"b"),
		(r#""\x2e\u{2e}/doc""#, "../doc"),
		(r#""\\""#, "\\"),
		("\"one \\\n\t\ttwo\"", "one two"),
		(r#"r"C:\""#, "C:\\"),
		(r##"r#"a " b"#"##, "a \" b"),
		(r#"b"bytes""#, "bytes"),
		(r#"br"raw\x""#, "raw\\x"),
		(r#"c"text""#, "text"),
		("\"open", "open"),
	] {
		assert_eq!(literal_list(text), [expected], "{text}");
	}
}

#[test]
fn letter_and_lifetime_open_no_string() {
	for text in [
		"'\"'; \"x\"",
		"'\\''; \"x\"",
		"'\\u{22}'; \"x\"",
		"&'a str; \"x\"",
		"b'\"'; \"x\"",
		"'\u{e9}'; \"x\"",
	] {
		assert_eq!(literal_list(text), ["x"], "{text}");
	}
}

#[test]
fn comment_holds_no_code() {
	for text in [
		"// \"no\"\nword",
		"//// \"no\"\nword",
		"/* \"no\" /* \"no\" */ \"no\" */ word",
		"/*** \"no\" */ word",
		"/**/ word",
	] {
		assert_eq!(literal_list(text), Vec::<String>::new(), "{text}");
		assert_eq!(word_list(text), ["word"], "{text}");
		assert!(
			!token_list(text)
				.iter()
				.any(|token| matches!(token, Token::Documentation(_))),
			"{text}"
		);
	}
}

#[test]
fn documentation_is_kept_line_by_line() {
	for text in ["/// a\n//! b\n", "/** a\n * b */", "/*! a\n b */"] {
		let line_list: Vec<String> = token_list(text)
			.into_iter()
			.filter_map(|token| match token {
				Token::Documentation(line) => Some(line.trim().to_owned()),
				Token::Literal(_) | Token::Sign(_) | Token::Word(_) => None,
			})
			.collect();
		assert_eq!(line_list, ["a", "b"], "{text}");
	}
}

#[test]
fn raw_name_is_its_word() {
	assert_eq!(word_list("r#type br b1"), ["type", "br", "b1"]);
}
