use crate::no_comment::cursor::Cursor;
use crate::no_comment::quote::{is_tripled, skip_escaped_on_line, skip_tripled};

const PREFIX_MAX_LEN: usize = 2;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Interpolated {
	pub quote: u8,
	pub raw: bool,
	pub tripled: bool,
}

pub(super) enum StringLiteral {
	Interpolated(Interpolated),
	Skipped,
}

pub(super) fn string_literal(cursor: &mut Cursor<'_>, prefix: &[u8]) -> Option<StringLiteral> {
	let quote = cursor.byte().filter(|byte| matches!(byte, b'"' | b'\''))?;
	if !is_string_prefix(prefix) {
		return None;
	}
	let tripled = is_tripled(cursor, quote);
	if has_letter(prefix, b'f') || has_letter(prefix, b't') {
		cursor.advance(if tripled { 3 } else { 1 });
		return Some(StringLiteral::Interpolated(Interpolated {
			quote,
			raw: has_letter(prefix, b'r'),
			tripled,
		}));
	}
	if tripled {
		skip_tripled(cursor, quote, true);
	} else {
		skip_escaped_on_line(cursor, quote);
	}
	Some(StringLiteral::Skipped)
}

fn is_string_prefix(prefix: &[u8]) -> bool {
	prefix.len() <= PREFIX_MAX_LEN
		&& prefix.iter().all(|letter| {
			matches!(
				letter.to_ascii_lowercase(),
				b'b' | b'f' | b'r' | b't' | b'u'
			)
		})
}

fn has_letter(prefix: &[u8], letter: u8) -> bool {
	prefix
		.iter()
		.any(|candidate| candidate.eq_ignore_ascii_case(&letter))
}
