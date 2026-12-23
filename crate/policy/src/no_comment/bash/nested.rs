use super::frame::{Command, Frame};
use super::lexer::{Lexer, Place};
use crate::no_comment::cursor::is_blank;

pub(super) fn arithmetic(lexer: &mut Lexer<'_>, byte: u8, depth: usize) {
	match byte {
		b'(' => lexer.replace(
			Frame::Arithmetic {
				depth: depth.saturating_add(1),
			},
			1,
		),
		b')' if depth > 0 => lexer.replace(
			Frame::Arithmetic {
				depth: depth.saturating_sub(1),
			},
			1,
		),
		b')' if lexer.cursor.byte_at(1) == Some(b')') => lexer.close(2, Place::Word),
		b')' => {
			lexer.replace(Frame::Substitution(Command::default()), 1);
			lexer.place = Place::Command;
		}
		_ => lexer.expansion(byte, false),
	}
}

pub(super) fn parameter(lexer: &mut Lexer<'_>, byte: u8, literal_quote: bool) {
	if byte == b'}' {
		lexer.close(1, Place::Word);
	} else {
		lexer.expansion(byte, literal_quote);
	}
}

pub(super) fn pattern(lexer: &mut Lexer<'_>, byte: u8, depth: usize, group: bool) {
	let deeper = |change: usize| Frame::Pattern {
		depth: change,
		group,
	};
	match byte {
		b'\n' => lexer.close(0, Place::Argument),
		_ if is_blank(byte) && depth == 0 => lexer.close(0, Place::Argument),
		b'(' => lexer.replace(deeper(depth.saturating_add(1)), 1),
		b')' if group && depth <= 1 => lexer.close(1, Place::Word),
		b')' if depth == 0 => lexer.close(0, Place::Argument),
		b')' => lexer.replace(deeper(depth.saturating_sub(1)), 1),
		_ => lexer.expansion(byte, false),
	}
}

pub(super) fn quoted(lexer: &mut Lexer<'_>, byte: u8) {
	if byte == b'"' {
		lexer.close(1, Place::Word);
	} else {
		lexer.expansion(byte, true);
	}
}
