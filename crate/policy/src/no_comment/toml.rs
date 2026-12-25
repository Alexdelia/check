use super::comment::Comment;
use super::cursor::Cursor;
use super::quote::{is_tripled, skip_escaped_on_line, skip_raw_on_line, skip_tripled};

const EXTRA_CLOSING_QUOTE_COUNT: usize = 2;

pub(super) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let mut comment_list = Vec::new();
	let mut cursor = Cursor::new(content);
	while let Some(byte) = cursor.byte() {
		match byte {
			b'#' => comment_list.push(cursor.line_comment()),
			b'"' | b'\'' if is_tripled(&cursor, byte) => skip_multi_line(&mut cursor, byte),
			b'"' => skip_escaped_on_line(&mut cursor, byte),
			b'\'' => skip_raw_on_line(&mut cursor, byte),
			_ => cursor.advance(1),
		}
	}
	comment_list
}

fn skip_multi_line(cursor: &mut Cursor<'_>, quote: u8) {
	skip_tripled(cursor, quote, quote == b'"');
	let extra = cursor
		.rest()
		.iter()
		.take(EXTRA_CLOSING_QUOTE_COUNT)
		.take_while(|byte| **byte == quote)
		.count();
	cursor.advance(extra);
}
