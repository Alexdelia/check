use crate::Policy::ByteOrderMark;
use crate::test_support::{assert_accepted, repaired, report};

#[test]
fn the_mark_is_told_and_taken_out_alone() {
	assert_eq!(
		report(&ByteOrderMark, "a", b"\xef\xbb\xbfa\xff\r\n"),
		["1: byte order mark at the start"]
	);
	assert_eq!(
		repaired(&ByteOrderMark, "a", b"\xef\xbb\xbfa\xff\r\n"),
		Some("a\\xff\\r\\n".to_owned())
	);
	assert_eq!(
		repaired(&ByteOrderMark, "a", b"\xef\xbb\xbf\xef\xbb\xbf"),
		Some(String::new())
	);
}

#[test]
fn a_mark_elsewhere_or_of_another_encoding_passes() {
	assert_accepted(
		&ByteOrderMark,
		"a",
		&[b"".as_slice(), b"a\xef\xbb\xbf", b"\xff\xfea", b"\xef\xbb"],
	);
}
