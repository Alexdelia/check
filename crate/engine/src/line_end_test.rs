use crate::line_end::{has_crlf, is_wholly_crlf, with_crlf, with_lf};

#[test]
fn every_line_gets_the_same_end() {
	for (given, crlf, lf) in [
		("", "", ""),
		("a", "a", "a"),
		("a\nb", "a\r\nb", "a\nb"),
		("a\r\nb\n", "a\r\nb\r\n", "a\nb\n"),
		("a\r\r\n\n", "a\r\r\n\r\n", "a\r\n\n"),
		("a\rb\r", "a\rb\r", "a\rb\r"),
	] {
		assert_eq!(with_crlf(given.as_bytes()), crlf.as_bytes(), "{given:?}");
		assert_eq!(with_lf(given.as_bytes()), lf.as_bytes(), "{given:?}");
	}
}

#[test]
fn whole_and_mixed_are_told_apart() {
	assert!(is_wholly_crlf(b"a\r\nb\r\nc"));
	assert!(!is_wholly_crlf(b"a\r\nb\n"));
	assert!(!is_wholly_crlf(b"a"));
	assert!(has_crlf(b"a\r\nb\n"));
	assert!(!has_crlf(b"a\rb\n"));
}
