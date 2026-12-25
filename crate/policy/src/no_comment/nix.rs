use super::comment::Comment;
use super::cursor::Cursor;
use super::slash::{BLOCK_OPENING, block_comment};

const INDENTED_QUOTE: &[u8] = b"''";
const INTERPOLATION: &[u8] = b"${";

#[derive(Clone, Copy, Eq, PartialEq)]
enum Frame {
	Brace,
	Indented,
	Quoted,
}

struct Lexer<'content> {
	comment_list: Vec<Comment>,
	cursor: Cursor<'content>,
	frame_list: Vec<Frame>,
}

impl Lexer<'_> {
	fn close(&mut self, count: usize) {
		let _: Option<Frame> = self.frame_list.pop();
		self.cursor.advance(count);
	}

	fn code(&mut self, byte: u8) {
		match byte {
			b'#' => self.comment_list.push(self.cursor.line_comment()),
			b'/' if self.cursor.starts_with(BLOCK_OPENING) => {
				self.comment_list.push(block_comment(&mut self.cursor));
			}
			b'"' => self.open(Frame::Quoted, 1),
			b'\'' if self.cursor.starts_with(INDENTED_QUOTE) => {
				self.open(Frame::Indented, INDENTED_QUOTE.len());
			}
			b'{' => self.open(Frame::Brace, 1),
			b'}' => self.close(1),
			b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.cursor.skip_while(is_identifier_byte),
			_ => self.cursor.advance(1),
		}
	}

	fn dollar(&mut self, literal_stop_list: &[u8]) {
		if self.cursor.starts_with(INTERPOLATION) {
			self.open(Frame::Brace, INTERPOLATION.len());
			return;
		}
		let stops = self
			.cursor
			.byte_at(1)
			.is_some_and(|next| literal_stop_list.contains(&next));
		self.cursor.advance(if stops { 1 } else { 2 });
	}

	fn indented(&mut self, byte: u8) {
		if byte == b'$' {
			self.dollar(b"'");
		} else if self.cursor.starts_with(INDENTED_QUOTE) {
			match self.cursor.byte_at(INDENTED_QUOTE.len()) {
				Some(b'\'' | b'$') => self.cursor.advance(3),
				Some(b'\\') => self.cursor.advance(4),
				_ => self.close(INDENTED_QUOTE.len()),
			}
		} else {
			self.cursor.advance(1);
		}
	}

	fn open(&mut self, frame: Frame, count: usize) {
		self.frame_list.push(frame);
		self.cursor.advance(count);
	}

	fn quoted(&mut self, byte: u8) {
		match byte {
			b'"' => self.close(1),
			b'$' => self.dollar(b"\"\\"),
			b'\\' => self.cursor.advance(2),
			_ => self.cursor.advance(1),
		}
	}
}

pub(super) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let mut lexer = Lexer {
		comment_list: Vec::new(),
		cursor: Cursor::new(content),
		frame_list: Vec::new(),
	};
	while let Some(byte) = lexer.cursor.byte() {
		match lexer.frame_list.last().copied() {
			None | Some(Frame::Brace) => lexer.code(byte),
			Some(Frame::Indented) => lexer.indented(byte),
			Some(Frame::Quoted) => lexer.quoted(byte),
		}
	}
	lexer.comment_list
}

const fn is_identifier_byte(byte: u8) -> bool {
	matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'\'')
}
