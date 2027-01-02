use std::path::Path;

use crate::FileState;
use crate::Policy::FinalNewline;
use crate::test_support::{assert_accepted, report};

fn assert_left_alone(name: &str, content: &[u8]) {
	let path = Path::new(name);
	assert_eq!(
		FinalNewline.judge(path, content, &FileState::default()),
		[],
		"{name} {content:?}"
	);
	assert_eq!(
		FinalNewline.repair(path, content, &FileState::default()),
		None,
		"{name} {content:?}"
	);
}

fn repaired(content: &[u8]) -> Option<Vec<u8>> {
	FinalNewline.repair(Path::new("a.txt"), content, &FileState::default())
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
	assert_eq!(repaired(b"a\n\r").unwrap(), b"a\n");
	assert_eq!(
		repaired(b"\xef\xbb\xbfcaf\xc3\xa9").unwrap(),
		b"\xef\xbb\xbfcaf\xc3\xa9\n"
	);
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

#[test]
fn final_newline_leaves_alone_what_is_not_text() {
	let late_nul = [vec![b'a'; 9000], b"\0b".to_vec()].concat();
	for content in [
		late_nul.as_slice(),
		b"\xff",
		b"caf\xe9",
		b"\xff\xfea\0",
		b"\n\x05hello",
		b"%PDF-1.4\n%%EOF",
	] {
		assert_left_alone("a", content);
	}
	assert_left_alone("a.sig", b"words");
}

#[test]
fn final_newline_leaves_alone_a_file_whose_only_line_end_is_a_carriage_return() {
	for content in [b"a\r".as_slice(), b"a\rb", b"\r"] {
		assert_left_alone("a.txt", content);
	}
}

#[test]
fn final_newline_sees_no_line_in_a_lone_byte_order_mark() {
	assert_left_alone("a.txt", b"\xef\xbb\xbf");
}
