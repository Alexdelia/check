use crate::no_comment::cursor::Cursor;

pub(super) fn opens_element(cursor: &Cursor<'_>) -> bool {
	let mut ahead = *cursor;
	ahead.advance(1);
	match ahead.byte() {
		Some(b'>') => return true,
		Some(b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$') => {}
		_ => return false,
	}
	let name_start = ahead;
	ahead.skip_while(is_name_byte);
	if name_start.starts_with(b"const ") {
		return false;
	}
	ahead.skip_while(|byte| byte.is_ascii_whitespace());
	!matches!(ahead.byte(), Some(b',' | b'=') | None) && ahead.word() != b"extends"
}

const fn is_name_byte(byte: u8) -> bool {
	matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$' | b'.' | b':' | b'-')
}
