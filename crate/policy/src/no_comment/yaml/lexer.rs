use std::mem;

use super::block_scalar::BlockScalar;
use crate::no_comment::comment::Comment;
use crate::no_comment::cursor::{Cursor, is_blank};
use crate::no_comment::quote::{skip_escaped, skip_raw};

const DOCUMENT_START: &[u8] = b"---";

struct Lexer<'content> {
	comment_list: Vec<Comment>,
	cursor: Cursor<'content>,
	flow_depth: usize,
	is_plain_open: bool,
	line_start: usize,
	parent: Option<usize>,
}

impl Lexer<'_> {
	fn block_scalar(&mut self) -> bool {
		let mut header = self.cursor;
		header.advance(1);
		let explicit = [header.byte(), header.byte_at(1)]
			.into_iter()
			.flatten()
			.find(u8::is_ascii_digit)
			.map(|digit| usize::from(digit.saturating_sub(b'0')));
		header.skip_while(|byte| matches!(byte, b'0'..=b'9' | b'+' | b'-'));
		let is_glued = header.byte() == Some(b'#');
		header.skip_while(is_blank);
		if is_glued || !matches!(header.byte(), Some(b'#' | b'\n') | None) {
			return false;
		}
		if header.byte() == Some(b'#') {
			self.comment_list.push(header.line_comment());
		}
		header.advance(1);
		let least_indentation = self.parent.map_or(0, |parent| parent.saturating_add(1));
		let base = self.parent.unwrap_or_default();
		let scalar = BlockScalar {
			explicit: explicit.map(|digit| base.saturating_add(digit)),
			least_indentation,
		};
		let len = scalar.len(header.rest());
		header.advance(len);
		self.cursor = header;
		self.line_start = self.cursor.position();
		true
	}

	const fn column(&self) -> usize {
		self.cursor.position().saturating_sub(self.line_start)
	}

	fn continues_plain(&mut self, byte: u8) -> bool {
		if byte == b'\n' || is_blank(byte) {
			return false;
		}
		let was_open = mem::take(&mut self.is_plain_open);
		let is_deeper = self.parent.is_some_and(|parent| self.column() > parent);
		was_open && is_deeper && self.flow_depth == 0 && byte != b'#'
	}

	fn ends_key(&self, cursor: &Cursor<'_>) -> bool {
		cursor.byte() == Some(b':')
			&& cursor.byte_at(1).is_none_or(|next| {
				next.is_ascii_whitespace()
					|| (self.flow_depth > 0 && matches!(next, b',' | b'[' | b']' | b'{' | b'}'))
			})
	}

	fn is_indicator(&self) -> bool {
		self.cursor
			.byte_at(1)
			.is_none_or(|next| next.is_ascii_whitespace())
	}

	fn key(&mut self, column: usize) {
		if self.flow_depth == 0 {
			self.parent = Some(column);
		}
		self.cursor.advance(1);
	}

	fn plain(&mut self) {
		let column = self.column();
		let in_flow = self.flow_depth > 0;
		let mut previous = b'_';
		while let Some(byte) = self.cursor.byte() {
			if self.ends_key(&self.cursor) {
				self.key(column);
				return;
			}
			let starts_comment = byte == b'#' && is_blank(previous);
			let ends_flow_item = in_flow && matches!(byte, b',' | b'[' | b']' | b'{' | b'}');
			if byte == b'\n' || starts_comment || ends_flow_item {
				self.is_plain_open = byte == b'\n';
				return;
			}
			previous = byte;
			self.cursor.advance(1);
		}
	}

	fn property(&mut self) {
		if self.flow_depth > 0 {
			self.cursor.skip_while(|byte| {
				!byte.is_ascii_whitespace() && !matches!(byte, b',' | b']' | b'}')
			});
		} else {
			self.cursor.skip_while(|byte| !byte.is_ascii_whitespace());
		}
	}

	fn quoted(&mut self, quote: u8) {
		let column = self.column();
		let opening = self.cursor;
		if quote == b'"' {
			skip_escaped(&mut self.cursor, quote);
		} else {
			skip_raw(&mut self.cursor, quote);
		}
		let passed = opening.until(self.cursor);
		if let Some(newline) = passed.iter().rposition(|byte| *byte == b'\n') {
			self.line_start = opening.position().saturating_add(newline).saturating_add(1);
		}
		let mut ahead = self.cursor;
		ahead.skip_while(is_blank);
		if self.flow_depth > 0 && ahead.byte() == Some(b':') || self.ends_key(&ahead) {
			self.cursor = ahead;
			self.key(column);
		}
	}

	fn token(&mut self, byte: u8) {
		let in_block = self.flow_depth == 0;
		let continues_plain = self.continues_plain(byte);
		match byte {
			b'\n' => {
				self.cursor.advance(1);
				self.line_start = self.cursor.position();
			}
			_ if is_blank(byte) => self.cursor.advance(1),
			_ if continues_plain => self.plain(),
			b'#' => self.comment_list.push(self.cursor.line_comment()),
			b'"' | b'\'' => self.quoted(byte),
			b'-' if self.column() == 0 && self.cursor.starts_with(DOCUMENT_START) => {
				self.parent = None;
				self.flow_depth = 0;
				self.cursor.advance(DOCUMENT_START.len());
			}
			b'-' | b'?' if in_block && self.is_indicator() => self.key(self.column()),
			b':' if self.is_indicator() => self.cursor.advance(1),
			b'|' | b'>' if in_block && self.block_scalar() => {}
			b'[' | b'{' => {
				self.flow_depth = self.flow_depth.saturating_add(1);
				self.cursor.advance(1);
			}
			b']' | b'}' => {
				self.flow_depth = self.flow_depth.saturating_sub(1);
				self.cursor.advance(1);
			}
			b',' if !in_block => self.cursor.advance(1),
			b'!' | b'&' | b'*' => self.property(),
			_ => self.plain(),
		}
	}
}

pub(in crate::no_comment) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let cursor = Cursor::new(content);
	let mut lexer = Lexer {
		comment_list: Vec::new(),
		cursor,
		flow_depth: 0,
		is_plain_open: false,
		line_start: cursor.position(),
		parent: None,
	};
	while let Some(byte) = lexer.cursor.byte() {
		lexer.token(byte);
	}
	lexer.comment_list
}
