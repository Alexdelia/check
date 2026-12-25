use super::element::opens_element;
use super::regex_literal::after_regex_literal;
use crate::no_comment::comment::Comment;
use crate::no_comment::cursor::Cursor;
use crate::no_comment::quote::{skip_escaped_on_line, skip_raw};
use crate::no_comment::slash::slash_comment;

const CONDITION_LIST: [&[u8]; 4] = [b"for", b"if", b"while", b"with"];
const KEYWORD_LIST: [&[u8]; 15] = [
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
	b"return",
	b"throw",
	b"typeof",
	b"void",
	b"yield",
];
const MISSED_REGEX_LIMIT: usize = 32;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Frame {
	Brace,
	Condition,
	Element,
	Paren,
	Tag(usize),
	Template,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Previous {
	ClosingBrace,
	Condition,
	Of,
	Operand,
	Operator,
}

struct Lexer<'content> {
	comment_list: Vec<Comment>,
	cursor: Cursor<'content>,
	frame_list: Vec<Frame>,
	markup: bool,
	missed_regex_count: usize,
	missed_regex_end: usize,
	previous: Previous,
}

impl<'content> Lexer<'content> {
	fn close(&mut self, count: usize, previous: Previous) {
		let _: Option<Frame> = self.frame_list.pop();
		self.pass(count, previous);
	}

	fn closing_brace(&mut self) {
		while matches!(
			self.frame_list.last(),
			Some(&(Frame::Condition | Frame::Paren))
		) {
			let _: Option<Frame> = self.frame_list.pop();
		}
		self.close(1, Previous::ClosingBrace);
	}

	fn closing_paren(&mut self) {
		match self.frame_list.last() {
			Some(&Frame::Condition) => self.close(1, Previous::Operator),
			Some(&Frame::Paren) => self.close(1, Previous::Operand),
			_ => self.pass(1, Previous::Operand),
		}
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
			b'(' => self.opening_paren(),
			b')' => self.closing_paren(),
			b'}' => self.closing_brace(),
			b']' | b'.' => self.pass(1, Previous::Operand),
			b'+' | b'-' if self.cursor.byte_at(1) == Some(byte) => self.cursor.advance(2),
			b'!' if self.previous == Previous::Operand && self.cursor.byte_at(1) != Some(b'=') => {
				self.cursor.advance(1);
			}
			b'<' if self.markup
				&& matches!(self.previous, Previous::Of | Previous::Operator)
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

	fn opening_paren(&mut self) {
		let frame = if self.previous == Previous::Condition {
			Frame::Condition
		} else {
			Frame::Paren
		};
		self.open(frame, 1);
	}

	fn pass(&mut self, count: usize, previous: Previous) {
		self.cursor.advance(count);
		self.previous = previous;
	}

	fn regex_literal(&mut self) -> Option<Cursor<'content>> {
		if self.cursor.position() >= self.missed_regex_end {
			self.missed_regex_count = 0;
		}
		if self.previous == Previous::Operand || self.missed_regex_count == MISSED_REGEX_LIMIT {
			return None;
		}
		match after_regex_literal(&self.cursor) {
			Ok(after) => {
				let opens_comment = matches!(after.byte(), Some(b'/' | b'*'));
				let may_divide = matches!(self.previous, Previous::ClosingBrace | Previous::Of);
				(!may_divide || !opens_comment).then_some(after)
			}
			Err(end) => {
				self.missed_regex_count = self.missed_regex_count.saturating_add(1);
				self.missed_regex_end = end;
				None
			}
		}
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
			missed_regex_count: 0,
			missed_regex_end: 0,
			previous: Previous::Operator,
		};
		lexer.cursor.skip_script_shebang();
		while let Some(byte) = lexer.cursor.byte() {
			match lexer.frame_list.last().copied() {
				None | Some(Frame::Brace | Frame::Condition | Frame::Paren) => lexer.code(byte),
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
		} else if let Some(after) = self.regex_literal() {
			self.cursor = after;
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
		let is_member = matches!(self.cursor.before().last(), Some(b'.' | b'#'));
		let start = self.cursor;
		self.cursor.skip_while(
			|byte| matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$' | 0x80..),
		);
		let word = start.until(self.cursor);
		self.previous = if is_member {
			Previous::Operand
		} else if word == b"of" {
			Previous::Of
		} else if CONDITION_LIST.contains(&word) {
			Previous::Condition
		} else if KEYWORD_LIST.contains(&word) {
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
