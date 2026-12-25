use super::frame::{Command, Frame};
use crate::no_comment::cursor::{Cursor, is_word_byte};
use crate::no_comment::quote::skip_escaped;

pub(super) fn dollar(cursor: &mut Cursor<'_>, in_quote: bool) -> Option<Frame> {
	match cursor.byte_at(1) {
		Some(b'(') if cursor.byte_at(2) == Some(b'(') => {
			cursor.advance(1);
			let opening = cursor.position();
			cursor.advance(2);
			Some(Frame::Arithmetic { depth: 0, opening })
		}
		Some(b'(') => {
			cursor.advance(2);
			Some(Frame::Substitution(Command::default()))
		}
		Some(b'{') => {
			cursor.advance(2);
			Some(Frame::Parameter {
				literal_quote: in_quote && !holds_pattern(*cursor),
			})
		}
		Some(b'\'') if !in_quote => {
			cursor.advance(1);
			skip_escaped(cursor, b'\'');
			None
		}
		Some(b'"') if !in_quote => {
			cursor.advance(2);
			Some(Frame::Quoted)
		}
		Some(b'#' | b'$' | b'!' | b'?' | b'*' | b'@' | b'-') => {
			cursor.advance(2);
			None
		}
		_ => {
			cursor.advance(1);
			None
		}
	}
}

fn holds_pattern(mut cursor: Cursor<'_>) -> bool {
	if matches!(cursor.byte(), Some(b'!' | b'#')) {
		cursor.advance(1);
	}
	if cursor.byte().is_some_and(is_word_byte) {
		cursor.skip_while(is_word_byte);
	} else {
		cursor.advance(1);
	}
	if cursor.byte() == Some(b'[') {
		cursor.skip_while(|byte| !matches!(byte, b']' | b'\n'));
		cursor.advance(1);
	}
	matches!(cursor.byte(), Some(b'#' | b'%' | b'/' | b'^' | b','))
}
