use super::cursor::Cursor;

fn skip_closed(cursor: &mut Cursor<'_>, quote: u8, on_line: bool) {
	let mut closing = *cursor;
	closing.advance(1);
	while !cursor.is_unclosed(quote)
		&& let Some(byte) = closing.byte()
	{
		match byte {
			b'\\' => closing.skip_escape(),
			b'\n' if on_line => break,
			_ => {
				closing.advance(1);
				if byte == quote {
					*cursor = closing;
					return;
				}
			}
		}
	}
	if !cursor.is_unclosed(quote) {
		cursor.mark_unclosed(quote, closing.position());
	}
	cursor.advance(1);
}

pub(super) fn skip_escaped(cursor: &mut Cursor<'_>, quote: u8) {
	skip_closed(cursor, quote, false);
}

pub(super) fn skip_escaped_on_line(cursor: &mut Cursor<'_>, quote: u8) {
	skip_closed(cursor, quote, true);
}

pub(super) fn skip_raw(cursor: &mut Cursor<'_>, quote: u8) {
	cursor.advance(1);
	let _: bool = cursor.skip_past(&[quote]);
}

pub(super) fn skip_raw_on_line(cursor: &mut Cursor<'_>, quote: u8) {
	let mut closing = *cursor;
	closing.advance(1);
	closing.skip_while(|byte| byte != quote && byte != b'\n');
	if closing.byte() == Some(quote) {
		*cursor = closing;
	}
	cursor.advance(1);
}

pub(super) fn is_tripled(cursor: &Cursor<'_>, quote: u8) -> bool {
	cursor.starts_with(&[quote; 3])
}

pub(super) fn skip_tripled(cursor: &mut Cursor<'_>, quote: u8, escapes: bool) {
	cursor.advance(3);
	while let Some(byte) = cursor.byte() {
		if escapes && byte == b'\\' {
			cursor.skip_escape();
		} else if is_tripled(cursor, quote) {
			cursor.advance(3);
			return;
		} else {
			cursor.advance(1);
		}
	}
}
