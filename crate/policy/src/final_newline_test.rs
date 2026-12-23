use std::path::Path;

use crate::Policy::FinalNewline;
use crate::test_support::{assert_accepted, report};

fn repaired(content: &[u8]) -> Option<Vec<u8>> {
	FinalNewline.repair(Path::new("a.txt"), content)
}

#[test]
fn final_newline_accepts_exactly_one() {
	assert_accepted(
		&FinalNewline,
		"a.txt",
		&["", "\n", "a\n", "a\n\nb\n", "a\r\n", "a\n \n"],
	);
	assert_accepted(&FinalNewline, "a.png", &[b"a\0b"]);
	for content in ["", "\n", "a\n", "a\r\n"] {
		assert_eq!(repaired(content.as_bytes()), None);
	}
	assert_eq!(repaired(b"a\0b"), None);
}

#[test]
fn final_newline_adds_the_missing_one() {
	assert_eq!(
		report(&FinalNewline, "a.txt", "a\nb"),
		["2: missing final newline"]
	);
	assert_eq!(repaired(b"a\nb").unwrap(), b"a\nb\n");
	assert_eq!(repaired(b"a").unwrap(), b"a\n");
	assert_eq!(repaired(b"a\r\nb").unwrap(), b"a\r\nb\r\n");
	assert_eq!(repaired(b"\xff").unwrap(), b"\xff\n");
	assert_eq!(repaired(b"a\r").unwrap(), b"a\r\n");
	assert_eq!(repaired(b"a\n\r").unwrap(), b"a\n");
}

#[test]
fn final_newline_removes_every_extra_one() {
	assert_eq!(
		report(&FinalNewline, "a.txt", "a\nb\n\n"),
		["3: 1 blank line at end of file"]
	);
	assert_eq!(
		report(&FinalNewline, "a.txt", "a\r\n\r\n\n"),
		["2: 2 blank lines at end of file"]
	);
	assert_eq!(repaired(b"a\nb\n\n\n").unwrap(), b"a\nb\n");
	assert_eq!(repaired(b"a\r\n\r\n").unwrap(), b"a\r\n");
	assert_eq!(repaired(b"\n\n").unwrap(), b"\n");
}
