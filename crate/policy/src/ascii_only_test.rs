use crate::Policy::AsciiOnly;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn ascii_only_refuses_any_byte_over_0x7f() {
	assert_refused(&AsciiOnly, "a.rs", &[b"na\xc3\xafve\n"]);
	assert_refused(&AsciiOnly, "accent.txt", &[b"\xc3\xa9\n"]);
	assert_refused(&AsciiOnly, "binary.rs", &[b"x\x00\nna\xc3\xafve\n"]);
	assert_refused(&AsciiOnly, "c d.rs", &[b"na\xc3\xafve\n"]);
	assert_refused(&AsciiOnly, "-w.txt", &[b"na\xc3\xafve\n"]);
	assert_refused(&AsciiOnly, "a.MD", &[b"na\xc3\xafve\n"]);
	assert_accepted(&AsciiOnly, "a.rs", &["plain\n", "", "\x7f\t\r\n"]);
	assert_accepted(&AsciiOnly, "a b.rs", &["plain\n"]);
	assert_accepted(&AsciiOnly, "-w.txt", &["plain\n"]);
}

#[test]
fn ascii_only_accepts_a_latin_letter_in_markdown() {
	assert_accepted(
		&AsciiOnly,
		"a.md",
		&["na\u{ef}ve\n", "\u{e9}t\u{e9}, gar\u{e7}on\n", "\u{1e9e}\n"],
	);
	assert_refused(
		&AsciiOnly,
		"a.md",
		&[
			"alpha \u{3b1}\n",
			"arrow \u{2192}\n",
			"a \u{2014} b\n",
			"a\u{a0}b\n",
			"2 \u{d7} 3\n",
			"e\u{301}\n",
			"\u{216b}\n",
			"\u{fffd}\n",
		],
	);
}

#[test]
fn ascii_only_names_the_first_refused_character_of_each_line() {
	assert_eq!(
		report(
			&AsciiOnly,
			"a.rs",
			"plain\nna\u{ef}ve \u{2014}\n\u{1f600}\n"
		),
		[
			"2:3: non-ASCII character U+00EF",
			"3:1: non-ASCII character U+1F600"
		]
	);
	assert_eq!(
		report(&AsciiOnly, "a.md", "\u{e9}t\u{e9} \u{2014} b\n"),
		["1:5: non-ASCII character U+2014"]
	);
}

#[test]
fn ascii_only_names_an_invalid_byte() {
	assert_eq!(
		report(&AsciiOnly, "a.rs", b"bad \xff\n"),
		["1:5: invalid UTF-8 byte 0xFF"]
	);
	assert_eq!(
		report(&AsciiOnly, "a.md", b"\xc3\xa9 \xff \xe2\x86\x92\n"),
		["1:3: invalid UTF-8 byte 0xFF"]
	);
}
