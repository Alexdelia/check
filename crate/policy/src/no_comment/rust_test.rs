use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn rust_refuses_every_comment_form() {
	assert_refused(
		&NoComment,
		"a.rs",
		&[
			"let x = 1; // note\n",
			"// note\n",
			"/// documents the item\n",
			"//! documents the module\n",
			"/** documents the item */\n",
			"// see https://x.y/z\n",
			"let x = 1; // https://x.y/z\n",
			"let x = y/* x */;\n",
			"x.f()/* x */;\n",
			"f(/* x */ a);\n",
			"let x = 1;// glued\n",
		],
	);
	assert_refused(&NoComment, "c d.rs", &["// note\n"]);
	assert_refused(&NoComment, "-n.rs", &["// note\n"]);
}

#[test]
fn rust_finds_a_comment_after_a_tricky_literal() {
	assert_refused(
		&NoComment,
		"a.rs",
		&[
			"const S: &'static str = \"x\"; // note\n",
			"fn f(x: &'a str) {} // note\n",
			"let s = r#\"a \" b\"#; // note\n",
			"let s = br##\"a \"# b\"##; // note\n",
			"let p = r\"C:\\\"; // note\n",
			"let c = '\\''; // note\n",
			"let c = '\\u{1F600}'; // note\n",
			"let c = '\"'; // note\n",
			"let c = '\u{e9}'; // note\n",
			"let c = '\u{2192}'; // note\n",
			"let c = '\u{1F600}'; // note\n",
			"let c = b'\"'; // note\n",
			"let r#type = 1; // note\n",
			"let s = \"TODO:\"; // note\n",
			"let s = \"open\n// note\n",
		],
	);
}

#[test]
fn rust_accepts_a_comment_opening_inside_a_literal() {
	assert_accepted(
		&NoComment,
		"a.rs",
		&[
			"let url = \"http://x\";\n#[derive(Debug)]\nlet s = r#\"a\"#;\n",
			"let s = \"a // b\";\n",
			"let s = \"a \\\" // b\";\n",
			"const S: &'static str = \"a // b\";\n",
			"let s = r#\"a \" // b\"#;\n",
			"let s = r##\"a \"# // b\"##;\n",
			"let s = r#\"open \"\n// a\n",
			"let s = cr#\"a \" // b\"#;\n",
			"let p = r\"C:\\\";\n",
			"let s = \"a /* b\"; // FIXME: x\n",
			"let half = total / 2;\n",
			"let x = 1;\n",
		],
	);
	assert_accepted(&NoComment, "a b.rs", &["let x = 1;\n"]);
	assert_accepted(&NoComment, "-n.rs", &["let x = 1;\n"]);
}

#[test]
fn rust_accepts_a_comment_opening_inside_a_multi_line_string() {
	assert_accepted(
		&NoComment,
		"a.rs",
		&[
			"let s = \"a\n// b\n/* c */\";\n",
			"let s = r#\"a\n// b\n\"#;\n",
			"let s = \"a \\\n\t// b\";\n",
		],
	);
}

#[test]
fn rust_reads_a_nested_block_comment_as_one() {
	assert_eq!(
		report(&NoComment, "a.rs", "/* a /* b */ c */ let x = 1;\n// d\n"),
		["1:1: comment", "2:1: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.rs", "let x = 1; /* open /* b */\n// c\n"),
		["1:12: comment"]
	);
}

#[test]
fn rust_skips_a_script_shebang_but_not_an_inner_attribute() {
	assert_accepted(
		&NoComment,
		"a.rs",
		&["#!/usr/bin/env run // x\nfn main() {}\n"],
	);
	assert_refused(&NoComment, "a.rs", &["#![no_std] // note\n"]);
}

#[test]
fn rust_refuses_a_comment_in_a_file_that_is_not_utf8_or_binary() {
	assert_eq!(
		report(&NoComment, "a.rs", b"x\xff // note\n"),
		["1:4: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.rs", b"x\x00\n// note\n"),
		["2:1: comment"]
	);
}
