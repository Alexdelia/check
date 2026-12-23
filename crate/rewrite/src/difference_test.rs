use std::path::Path;

use finding::Finding;

use crate::difference::{difference, first_line, is_blank};

#[test]
fn line_is_the_one_of_the_first_other_byte_in_the_judged_content() {
	let cases: [(&[u8], &[u8], u32); 12] = [
		(b"a\nb\n", b"x\nb\n", 1),
		(b"a\nb\nc\n", b"a\nb\nx\n", 3),
		(b"a\nb", b"a\nb\n", 2),
		(b"a\nb\n", b"a\nb", 2),
		(b"a\nb\n\n\n", b"a\nb\n", 3),
		(b"a\nb\n", b"a\nb\nc\n", 2),
		(b"a\r\nb\r\n", b"a\nb\n", 1),
		(b"a\nb\r\n", b"a\nb\n", 2),
		(b"\n\na\n", b"a\n", 1),
		(b"", b"a\n", 1),
		(b"\n", b"", 1),
		(b"a\n  b\n", b"a\n\tb\n", 2),
	];
	for (judged, content, expected) in cases {
		assert_eq!(
			first_line(judged, content),
			expected,
			"{judged:?} -> {content:?}"
		);
	}
}

#[test]
fn finding_has_a_place_and_no_code() {
	assert_eq!(
		difference(Path::new("a.lua"), b"a\nb", b"a\nc"),
		Finding::error("not formatted").at("a.lua").line(2)
	);
}

#[test]
fn blank_is_only_white_space() {
	assert!(is_blank(b""));
	assert!(is_blank(b" \t\r\n"));
	assert!(!is_blank(b"\n\0\n"));
}
