use crate::no_comment::cursor::Cursor;

pub(super) fn skip_regex_literal(cursor: &mut Cursor<'_>) -> bool {
	let mut closing = *cursor;
	closing.advance(1);
	let mut in_class = false;
	while let Some(byte) = closing.byte() {
		match byte {
			b'\n' => return false,
			b'\\' if closing.byte_at(1) != Some(b'\n') => closing.advance(2),
			b'/' if !in_class => {
				closing.advance(1);
				*cursor = closing;
				return true;
			}
			_ => {
				in_class = byte == b'[' || (in_class && byte != b']');
				closing.advance(1);
			}
		}
	}
	false
}
