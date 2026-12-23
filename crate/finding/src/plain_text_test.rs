use proptest::collection::vec;
use proptest::prelude::{any, proptest};

use crate::plain_text;

#[test]
fn color_is_removed() {
	assert_eq!(
		plain_text(b"\x1b[1m\x1b[91merror\x1b[0m\x1b[1m: no\x1b(B\x1b[m\x1b[38;2;1;2;3m!\x1b[0m"),
		"error: no!"
	);
}

#[test]
fn link_keeps_its_label() {
	assert_eq!(
		plain_text(b"see \x1b]8;;https://a.b\x1b\\rule\x1b]8;;\x1b\\ and \x1b]0;title\x07end"),
		"see rule and end"
	);
}

#[test]
fn unterminated_escape_loses_no_text() {
	assert_eq!(plain_text(b"a\x1b]8;;b\nc\x1b["), "a8;;b\nc");
	assert_eq!(plain_text(b"a\x1b]b\x1bc"), "ab");
	assert_eq!(plain_text(b"a\x1b"), "a");
}

#[test]
fn progress_collapses_to_its_last_state() {
	assert_eq!(plain_text(b"10%\r20%\r100%\ndone\r\n"), "100%\ndone");
	assert_eq!(
		plain_text(b"10%\r\x1b[Kdone\nleft\r\x1b[K\nend"),
		"done\n\nend"
	);
	assert_eq!(plain_text(b"10%\x1b[2Kdone\x1b[K"), "done");
	assert_eq!(plain_text(b"kept\r"), "kept");
}

#[test]
fn trailing_blank_line_is_dropped() {
	assert_eq!(plain_text(b"\n  a\n\n \n\n"), "\n  a");
	assert_eq!(plain_text(b" \n\n"), "");
}

#[test]
fn control_character_and_invalid_byte_are_readable() {
	assert_eq!(plain_text(b"a\x00\tb\x08\x7f\xff"), "a\tb\u{fffd}");
}

proptest! {
	#[test]
	fn no_escape_byte_is_left(byte_list in vec(any::<u8>(), 0..200)) {
		assert!(!plain_text(&byte_list).contains('\u{1b}'));
	}

	#[test]
	fn no_escape_byte_is_left_in_terminal_text(text in r"([\x1b\r\n\\\[\]mK;28a \x07]|\x1b\]|\x1b\[)*") {
		assert!(!plain_text(text.as_bytes()).contains('\u{1b}'));
	}
}
