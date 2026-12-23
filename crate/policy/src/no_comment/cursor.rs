use super::comment::{Comment, CommentKind};
use crate::byte_search::byte_position;

const SHEBANG: &[u8] = b"#!";

#[derive(Clone, Copy, Debug)]
pub(super) struct Cursor<'content> {
	content: &'content [u8],
	position: usize,
}

impl<'content> Cursor<'content> {
	pub(super) fn advance(&mut self, count: usize) {
		self.position = self.position.saturating_add(count).min(self.content.len());
	}

	pub(super) fn before(&self) -> &'content [u8] {
		self.content.get(..self.position).unwrap_or_default()
	}

	pub(super) fn byte(&self) -> Option<u8> {
		self.content.get(self.position).copied()
	}

	pub(super) fn byte_at(&self, ahead: usize) -> Option<u8> {
		self.content
			.get(self.position.saturating_add(ahead))
			.copied()
	}

	pub(super) fn line_comment(&mut self) -> Comment {
		let start = self.position;
		self.skip_line();
		Comment {
			end: self.position,
			kind: CommentKind::Line,
			start,
		}
	}

	pub(super) const fn new(content: &'content [u8]) -> Self {
		Self {
			content,
			position: 0,
		}
	}

	pub(super) const fn position(&self) -> usize {
		self.position
	}

	pub(super) fn rest(&self) -> &'content [u8] {
		self.content.get(self.position..).unwrap_or_default()
	}

	pub(super) fn skip_escape(&mut self) {
		let escapes_newline = self.byte_at(1) == Some(b'\r') && self.byte_at(2) == Some(b'\n');
		self.advance(if escapes_newline { 3 } else { 2 });
	}

	fn skip_line(&mut self) {
		let rest = self.rest();
		self.advance(byte_position(rest, b'\n').unwrap_or(rest.len()));
	}

	pub(super) fn skip_past(&mut self, needle: &[u8]) -> bool {
		let found = self
			.rest()
			.windows(needle.len())
			.position(|window| window == needle);
		if let Some(index) = found {
			self.advance(index.saturating_add(needle.len()));
		}
		found.is_some()
	}

	pub(super) fn skip_script_shebang(&mut self) {
		if self.starts_with(SHEBANG) && !self.starts_with(b"#![") {
			self.skip_line();
		}
	}

	pub(super) fn skip_while<A>(&mut self, accepts: A)
	where
		A: Fn(u8) -> bool,
	{
		let rest = self.rest();
		let count = rest
			.iter()
			.position(|byte| !accepts(*byte))
			.unwrap_or(rest.len());
		self.advance(count);
	}

	pub(super) fn starts_with(&self, prefix: &[u8]) -> bool {
		self.rest().starts_with(prefix)
	}

	pub(super) fn until(&self, end: Self) -> &'content [u8] {
		self.content
			.get(self.position..end.position)
			.unwrap_or_default()
	}

	pub(super) fn word(&mut self) -> &'content [u8] {
		let start = *self;
		self.skip_while(is_word_byte);
		start.until(*self)
	}
}

pub(super) const fn is_blank(byte: u8) -> bool {
	matches!(byte, b' ' | b'\t' | b'\r')
}

pub(super) const fn is_word_byte(byte: u8) -> bool {
	matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 0x80..)
}
