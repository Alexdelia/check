use super::element::opens_element;
use super::regex_literal::skip_regex_literal;
use crate::no_comment::comment::Comment;
use crate::no_comment::cursor::Cursor;
use crate::no_comment::quote::{skip_escaped_on_line, skip_raw};
use crate::no_comment::slash::slash_comment;

const KEYWORD_LIST: [&[u8]; 16] = [
	b"await",
	b"case",
	b"default",
	b"delete",
	b"do",
	b"else",
	b"extends",
	b"in",
	b"instanceof",
	b"new",
	b"of",
	b"return",
	b"throw",
	b"typeof",
	b"void",
	b"yield",
];

#[derive(Clone, Copy, Eq, PartialEq)]
enum Frame {
	Brace,
	Element,
	Tag(usize),
	Template,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Previous {
	ClosingBrace,
	Operand,
	Operator,
}

struct Lexer<'content> {
	comment_list: Vec<Comment>,
	cursor: Cursor<'content>,
	frame_list: Vec<Frame>,
	markup: bool,
	previous: Previous,
}

impl<'content> Lexer<'content> {
	fn close(&mut self, count: usize, previous: Previous) {
		let _: Option<Frame> = self.frame_list.pop();
		self.pass(count, previous);
	}

	fn code(&mut self, byte: u8) {
		match byte {
			_ if byte.is_ascii_whitespace() => self.cursor.advance(1),
			b'/' => self.slash(),
			b'"' | b'\'' => {
				skip_escaped_on_line(&mut self.cursor, byte);
				self.previous = Previous::Operand;
			}
			b'`' => self.open(Frame::Template, 1),
			b'{' => self.open(Frame::Brace, 1),
			b'}' => self.close(1, Previous::ClosingBrace),
			b')' | b']' | b'.' => self.pass(1, Previous::Operand),
			b'+' | b'-' if self.cursor.byte_at(1) == Some(byte) => self.cursor.advance(2),
			b'!' if self.previous == Previous::Operand && self.cursor.byte_at(1) != Some(b'=') => {
				self.cursor.advance(1);
			}
			b'<' if self.markup
				&& self.previous == Previous::Operator
				&& opens_element(&self.cursor) =>
			{
				self.open(Frame::Tag(0), 1);
			}
			b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$' | 0x80.. => self.word(),
			_ => self.pass(1, Previous::Operator),
		}
	}

	fn element(&mut self, byte: u8) {
		match byte {
			b'{' => self.open(Frame::Brace, 1),
			b'<' if self.cursor.byte_at(1) == Some(b'/') => {
				self.cursor.skip_while(|inner| inner != b'>');
				self.close(1, Previous::Operand);
			}
			b'<' => self.open(Frame::Tag(0), 1),
			_ => self.cursor.advance(1),
		}
	}

	fn is_inside_markup(&self) -> bool {
		self.frame_list
			.iter()
			.any(|frame| matches!(*frame, Frame::Element | Frame::Tag(_)))
	}

	fn open(&mut self, frame: Frame, count: usize) {
		self.frame_list.push(frame);
		self.pass(count, Previous::Operator);
	}

	fn pass(&mut self, count: usize, previous: Previous) {
		self.cursor.advance(count);
		self.previous = previous;
	}

	fn replace(&mut self, frame: Frame) {
		let _: Option<Frame> = self.frame_list.pop();
		self.open(frame, 1);
	}

	fn run(content: &'content [u8], markup: bool) -> Self {
		let mut lexer = Self {
			comment_list: Vec::new(),
			cursor: Cursor::new(content),
			frame_list: Vec::new(),
			markup,
			previous: Previous::Operator,
		};
		lexer.cursor.skip_script_shebang();
		while let Some(byte) = lexer.cursor.byte() {
			match lexer.frame_list.last().copied() {
				None | Some(Frame::Brace) => lexer.code(byte),
				Some(Frame::Element) => lexer.element(byte),
				Some(Frame::Tag(type_depth)) => lexer.tag(byte, type_depth),
				Some(Frame::Template) => lexer.template(byte),
			}
		}
		lexer
	}

	fn slash(&mut self) {
		if let Some(comment) = slash_comment(&mut self.cursor) {
			self.comment_list.push(comment);
		} else if self.previous != Previous::Operand && skip_regex_literal(&mut self.cursor) {
			self.previous = Previous::Operand;
		} else {
			self.pass(1, Previous::Operator);
		}
	}

	fn tag(&mut self, byte: u8, type_depth: usize) {
		match byte {
			b'"' | b'\'' => skip_raw(&mut self.cursor, byte),
			b'{' => self.open(Frame::Brace, 1),
			b'/' if self.cursor.byte_at(1) == Some(b'>') => self.close(2, Previous::Operand),
			b'/' => match slash_comment(&mut self.cursor) {
				Some(comment) => self.comment_list.push(comment),
				None => self.cursor.advance(1),
			},
			b'<' => self.replace(Frame::Tag(type_depth.saturating_add(1))),
			b'>' if type_depth == 0 => self.replace(Frame::Element),
			b'>' => self.replace(Frame::Tag(type_depth.saturating_sub(1))),
			_ => self.cursor.advance(1),
		}
	}

	fn template(&mut self, byte: u8) {
		match byte {
			b'\\' => self.cursor.advance(2),
			b'`' => self.close(1, Previous::Operand),
			b'$' if self.cursor.byte_at(1) == Some(b'{') => self.open(Frame::Brace, 2),
			_ => self.cursor.advance(1),
		}
	}

	fn word(&mut self) {
		let is_member = self.cursor.before().last() == Some(&b'.');
		let start = self.cursor;
		self.cursor.skip_while(
			|byte| matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$' | 0x80..),
		);
		let is_keyword = KEYWORD_LIST.contains(&start.until(self.cursor));
		self.previous = if is_keyword && !is_member {
			Previous::Operator
		} else {
			Previous::Operand
		};
	}
}

pub(in crate::no_comment) fn comment_list(content: &[u8], markup: bool) -> Vec<Comment> {
	let lexer = Lexer::run(content, markup);
	if lexer.is_inside_markup() {
		return Lexer::run(content, false).comment_list;
	}
	lexer.comment_list
}
