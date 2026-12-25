use super::string_literal::{Interpolated, StringLiteral, string_literal};
use crate::no_comment::comment::{Comment, CommentKind};
use crate::no_comment::cursor::{Cursor, is_blank, is_word_byte};
use crate::no_comment::quote::is_tripled;

const DEFINITION_LIST: [&[u8]; 3] = [b"async", b"class", b"def"];
const FORM_FEED: u8 = 0x0C;
const NAMED_CHARACTER: &[u8] = b"\\N{";

#[derive(Clone, Copy)]
enum Frame {
	Bracket,
	Field,
	FormatSpec,
	Text(Interpolated),
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Statement {
	Definition,
	Other,
	Start,
	Text(Comment),
}

struct Lexer<'content> {
	comment_list: Vec<Comment>,
	cursor: Cursor<'content>,
	frame_list: Vec<Frame>,
	statement: Statement,
}

impl Lexer<'_> {
	fn begin_text(&mut self, start: usize) {
		if self.frame_list.is_empty() && self.statement == Statement::Start {
			self.statement = Statement::Text(Comment {
				end: start,
				kind: CommentKind::Docstring,
				start,
			});
		}
	}

	fn close(&mut self, count: usize) {
		let _: Option<Frame> = self.frame_list.pop();
		self.cursor.advance(count);
		self.extend_text();
	}

	fn code(&mut self, byte: u8) {
		match byte {
			b'\n' | b';' => {
				self.cursor.advance(1);
				self.end_statement();
			}
			b'#' => self.comment_list.push(self.cursor.line_comment()),
			b'\\' => self.cursor.skip_escape(),
			_ if is_blank(byte) || byte == FORM_FEED => self.cursor.advance(1),
			b'"' | b'\'' => self.string_or_word(),
			_ if is_word_byte(byte) => self.string_or_word(),
			b':' => self.colon(),
			b'(' | b'[' | b'{' => {
				self.other_token();
				self.open(Frame::Bracket, 1);
			}
			b')' | b']' | b'}' => self.close(1),
			_ => {
				self.other_token();
				self.cursor.advance(1);
			}
		}
	}

	fn colon(&mut self) {
		self.cursor.advance(1);
		match self.frame_list.last_mut() {
			Some(frame @ &mut Frame::Field) => *frame = Frame::FormatSpec,
			None if self.statement == Statement::Definition => self.statement = Statement::Start,
			None => self.statement = Statement::Other,
			Some(_) => {}
		}
	}

	fn end_statement(&mut self) {
		if !self.frame_list.is_empty() {
			return;
		}
		if let Statement::Text(docstring) = self.statement {
			self.comment_list.push(docstring);
		}
		self.statement = Statement::Start;
	}

	const fn extend_text(&mut self) {
		if !self.frame_list.is_empty() {
			return;
		}
		if let Statement::Text(ref mut docstring) = self.statement {
			docstring.end = self.cursor.position();
		}
	}

	fn format_spec(&mut self, byte: u8) {
		match byte {
			b'{' => self.open(Frame::Field, 1),
			b'}' => self.close(1),
			_ => self.cursor.advance(1),
		}
	}

	fn open(&mut self, frame: Frame, count: usize) {
		self.frame_list.push(frame);
		self.cursor.advance(count);
	}

	fn other_token(&mut self) {
		if self.frame_list.is_empty() && self.statement != Statement::Definition {
			self.statement = Statement::Other;
		}
	}

	fn string_or_word(&mut self) {
		let start = self.cursor.position();
		let word = self.cursor.word();
		match string_literal(&mut self.cursor, word) {
			Some(StringLiteral::Interpolated(literal)) => {
				self.begin_text(start);
				self.frame_list.push(Frame::Text(literal));
			}
			Some(StringLiteral::Skipped) => {
				self.begin_text(start);
				self.extend_text();
			}
			None if self.statement == Statement::Start
				&& self.frame_list.is_empty()
				&& DEFINITION_LIST.contains(&word) =>
			{
				self.statement = Statement::Definition;
			}
			None => self.other_token(),
		}
	}

	fn text(&mut self, byte: u8, literal: Interpolated) {
		match byte {
			b'\\' if !literal.raw && self.cursor.starts_with(NAMED_CHARACTER) => {
				self.cursor
					.skip_while(|inner| !matches!(inner, b'}' | b'\n'));
				self.cursor.advance(1);
			}
			b'\\' if matches!(self.cursor.byte_at(1), Some(b'{' | b'}')) => self.cursor.advance(1),
			b'\\' => self.cursor.skip_escape(),
			b'{' | b'}' if self.cursor.byte_at(1) == Some(byte) => self.cursor.advance(2),
			b'{' => self.open(Frame::Field, 1),
			b'\n' if !literal.tripled => self.close(0),
			_ if byte == literal.quote && !literal.tripled => self.close(1),
			_ if byte == literal.quote && is_tripled(&self.cursor, byte) => self.close(3),
			_ => self.cursor.advance(1),
		}
	}
}

pub(in crate::no_comment) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let mut lexer = Lexer {
		comment_list: Vec::new(),
		cursor: Cursor::new(content),
		frame_list: Vec::new(),
		statement: Statement::Start,
	};
	while let Some(byte) = lexer.cursor.byte() {
		match lexer.frame_list.last().copied() {
			None | Some(Frame::Bracket | Frame::Field) => lexer.code(byte),
			Some(Frame::FormatSpec) => lexer.format_spec(byte),
			Some(Frame::Text(literal)) => lexer.text(byte, literal),
		}
	}
	lexer.end_statement();
	lexer
		.comment_list
		.sort_unstable_by_key(|comment| comment.start);
	lexer.comment_list
}
