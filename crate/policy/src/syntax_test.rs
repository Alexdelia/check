use crate::Policy::Syntax;
use crate::test_support::{assert_accepted, report};

#[test]
fn syntax_accepts_a_valid_document() {
	assert_accepted(&Syntax, "a.toml", &["", "a = 1\n[b]\nc = \"d\"\n"]);
	assert_accepted(
		&Syntax,
		"a.json",
		&["{\"a\": [1, null, \"\\u00e9\"]}\n", "1\n"],
	);
	assert_accepted(
		&Syntax,
		"a.json",
		&[["[".repeat(500), "]".repeat(500)].concat()],
	);
}

#[test]
fn syntax_locates_a_toml_error() {
	let error_list = report(&Syntax, "a.toml", "a = 1\nb = \n");
	assert_eq!(error_list.len(), 1);
	assert!(error_list[0].starts_with("2:5: "), "{error_list:?}");
	let duplicate = report(&Syntax, "Cargo.toml", "\u{e9} = 1\n");
	assert!(duplicate[0].starts_with("1:1: "), "{duplicate:?}");
	assert_eq!(
		report(&Syntax, "a.toml", "a = 1\na = 2\n"),
		["2:1: duplicate key"]
	);
}

#[test]
fn syntax_locates_a_json_error() {
	assert_eq!(
		report(&Syntax, "a.json", "{\n\t\"a\": 1,\n}\n"),
		["3:1: key must be a string"]
	);
	assert_eq!(
		report(&Syntax, "a.json", "{\"\u{e9}\": x}\n"),
		["1:7: expected value"]
	);
	assert_eq!(
		report(&Syntax, "a.json", ""),
		["1:1: EOF while parsing a value"]
	);
	assert_eq!(
		report(&Syntax, "a.json", "1\n2\n"),
		["2:1: trailing characters"]
	);
}

#[test]
fn a_byte_order_mark_is_no_error_of_the_syntax() {
	for (path, text) in [
		("a.json", "{}\n"),
		("a.toml", "a = 1\n"),
		("a.yaml", "a: 1\n"),
	] {
		let marked = format!("\u{feff}{text}");
		assert_eq!(report(&Syntax, path, marked.as_bytes()), [""; 0], "{path}");
	}
	assert_eq!(
		report(&Syntax, "a.json", "\u{feff}{\"a\": x}\n"),
		["1:7: expected value"]
	);
}

#[test]
fn syntax_refuses_a_document_that_is_not_utf8() {
	for path in ["a.toml", "a.json"] {
		assert_eq!(
			report(&Syntax, path, b"\n\"\xff\""),
			["2:2: invalid UTF-8"],
			"{path}"
		);
	}
}

#[test]
fn syntax_skips_a_file_that_allows_comments_or_is_neither() {
	for path in [
		"a.jsonc",
		"tsconfig.json",
		"web/tsconfig.build.json",
		".vscode/settings.json",
		"web/.vscode/launch.json",
		".devcontainer.json",
		".devcontainer/devcontainer.json",
		"a.txt",
	] {
		assert_accepted(&Syntax, path, &["{ // note\n}"]);
	}
	for path in ["my-tsconfig.json", ".vscode/sub/a.json", "vscode/a.json"] {
		assert_eq!(report(&Syntax, path, "{ // note\n}").len(), 1, "{path}");
	}
}

#[test]
fn syntax_refuses_a_document_holding_a_nul() {
	for path in ["a.toml", "a.json"] {
		assert_eq!(report(&Syntax, path, b"\0").len(), 1, "{path}");
	}
}
