use super::expansion::dollar;
use super::frame::{Command, Frame};
use super::heredoc::Heredoc;
use super::heredoc_body::{heredoc_body, skip_heredoc_list};
use super::nested::{arithmetic, parameter, pattern, quoted};
use crate::no_comment::comment::{Comment, CommentKind};
use crate::no_comment::cursor::{Cursor, is_blank, is_word_byte};
use crate::no_comment::quote::skip_raw;

const COMMAND_PREFIX_LIST: [&[u8]; 8] = [
	b"do", b"elif", b"else", b"if", b"then", b"time", b"until", b"while",
];
const REGEX_OPERATOR: &[u8] = b"=~";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Place {
	Argument,
	Command,
	Word,
}

pub(super) struct Lexer<'content> {
	pub command: Command,
	pub comment_list: Vec<Comment>,
	pub cursor: Cursor<'content>,
	pub frame_list: Vec<Frame>,
	pub heredoc_depth: usize,
	pub heredoc_list: Vec<Heredoc>,
	pub misread_arithmetic_count: usize,
	pub missed_heredoc_count: usize,
	pub place: Place,
}

impl<'content> Lexer<'content> {
	fn backtick(&mut self) {
		if self.is_in_backtick() {
			self.close(1, Place::Word);
		} else {
			self.open(Frame::Backtick(Command::default()), 1);
			self.place = Place::Command;
		}
	}

	fn blank(&mut self) {
		self.cursor.skip_while(is_blank);
		if self.place == Place::Word {
			self.place = Place::Argument;
		}
	}

	pub(super) fn close(&mut self, count: usize, place: Place) {
		let _: Option<Frame> = self.frame_list.pop();
		self.cursor.advance(count);
		self.place = place;
	}

	fn closing_paren(&mut self) {
		match self.frame_list.last().copied() {
			Some(Frame::Paren(Command { case_depth: 0 })) => self.close(1, Place::Argument),
			Some(Frame::Substitution(Command { case_depth: 0 })) => self.close(1, Place::Word),
			_ => self.operator(),
		}
	}

	fn code(&mut self, byte: u8) {
		match byte {
			b'\n' => self.newline(),
			_ if is_blank(byte) => self.blank(),
			b'#' if self.place != Place::Word => self.comment(),
			b'(' => self.opening_paren(),
			b')' => self.closing_paren(),
			b';' | b'&' | b'|' => self.operator(),
			b'<' | b'>' => self.redirection(),
			b'=' if self.place != Place::Word && self.cursor.starts_with(REGEX_OPERATOR) => {
				self.regex_operator();
			}
			b'{' | b'!' if self.place != Place::Word => {
				self.cursor.advance(1);
				let is_alone = self
					.cursor
					.byte()
					.is_some_and(|next| next.is_ascii_whitespace());
				self.place = if is_alone {
					Place::Command
				} else {
					Place::Word
				};
			}
			_ if is_word_byte(byte) => self.word(),
			_ => self.expansion(byte, false),
		}
	}

	fn command(&mut self) -> &mut Command {
		match self.frame_list.last_mut() {
			Some(
				&mut (Frame::Backtick(ref mut command)
				| Frame::Paren(ref mut command)
				| Frame::Substitution(ref mut command)),
			) => command,
			_ => &mut self.command,
		}
	}

	fn comment(&mut self) {
		if self.is_in_backtick() {
			let start = self.cursor.position();
			self.cursor.skip_while(|byte| !matches!(byte, b'\n' | b'`'));
			self.comment_list.push(Comment {
				end: self.cursor.position(),
				kind: CommentKind::Line,
				start,
			});
		} else {
			self.comment_list.push(self.cursor.line_comment());
		}
	}

	fn escape(&mut self) {
		if !matches!(self.cursor.byte_at(1), Some(b'\n' | b'\r')) {
			self.place = Place::Word;
		}
		self.cursor.skip_escape();
	}

	pub(super) fn expansion(&mut self, byte: u8, in_quote: bool) {
		if byte == b'\\' {
			self.escape();
			return;
		}
		self.place = Place::Word;
		match byte {
			b'\'' if !in_quote => skip_raw(&mut self.cursor, byte),
			b'"' => self.open(Frame::Quoted, 1),
			b'`' => self.backtick(),
			b'$' => {
				if let Some(frame) = dollar(&mut self.cursor, in_quote) {
					let is_code = matches!(frame, Frame::Substitution(_));
					self.open(frame, 0);
					if is_code {
						self.place = Place::Command;
					}
				}
			}
			_ => self.cursor.advance(1),
		}
	}

	fn is_in_backtick(&self) -> bool {
		matches!(self.frame_list.last(), Some(&Frame::Backtick(_)))
	}

	pub(super) const fn new(cursor: Cursor<'content>) -> Self {
		Self {
			command: Command { case_depth: 0 },
			comment_list: Vec::new(),
			cursor,
			frame_list: Vec::new(),
			heredoc_depth: 0,
			heredoc_list: Vec::new(),
			misread_arithmetic_count: 0,
			missed_heredoc_count: 0,
			place: Place::Command,
		}
	}

	fn newline(&mut self) {
		self.cursor.advance(1);
		self.place = Place::Command;
		skip_heredoc_list(self);
	}

	fn open(&mut self, frame: Frame, count: usize) {
		self.frame_list.push(frame);
		self.cursor.advance(count);
	}

	fn opening_paren(&mut self) {
		let previous = self.cursor.before().last();
		let is_group = matches!(previous, Some(b'?' | b'*' | b'+' | b'@'));
		let is_process = matches!(previous, Some(b'<' | b'>'));
		if self.place != Place::Word && !is_process && self.cursor.byte_at(1) == Some(b'(') {
			let opening = self.cursor.position();
			self.open(Frame::Arithmetic { depth: 0, opening }, 2);
		} else if self.place == Place::Word && is_group {
			self.open(
				Frame::Pattern {
					depth: 1,
					group: true,
				},
				1,
			);
		} else {
			self.open(Frame::Paren(Command::default()), 1);
			self.place = Place::Command;
		}
	}

	fn operator(&mut self) {
		self.cursor.advance(1);
		self.place = Place::Command;
	}

	pub(super) fn read(&mut self) {
		while let Some(byte) = self.cursor.byte() {
			match self.frame_list.last().copied() {
				None | Some(Frame::Backtick(_) | Frame::Paren(_) | Frame::Substitution(_)) => {
					self.code(byte);
				}
				Some(Frame::Arithmetic { depth, opening }) => {
					arithmetic(self, byte, depth, opening);
				}
				Some(Frame::HeredocBody) => heredoc_body(self, byte),
				Some(Frame::Parameter { literal_quote }) => {
					parameter(self, byte, literal_quote);
				}
				Some(Frame::Pattern { depth, group }) => pattern(self, byte, depth, group),
				Some(Frame::Quoted) => quoted(self, byte),
			}
		}
	}

	fn redirection(&mut self) {
		if self.cursor.starts_with(b"<<<") {
			self.cursor.advance(3);
		} else if let Some(heredoc) = Heredoc::read(&mut self.cursor) {
			self.heredoc_list.push(heredoc);
		} else {
			self.cursor.advance(1);
		}
		self.place = Place::Argument;
	}

	fn regex_operator(&mut self) {
		self.cursor.advance(REGEX_OPERATOR.len());
		self.cursor.skip_while(is_blank);
		if self.cursor.byte() == Some(b'#') {
			self.place = Place::Argument;
			return;
		}
		self.open(
			Frame::Pattern {
				depth: 0,
				group: false,
			},
			0,
		);
	}

	pub(super) fn replace(&mut self, frame: Frame, count: usize) {
		let _: Option<Frame> = self.frame_list.pop();
		self.open(frame, count);
	}

	fn word(&mut self) {
		let place = self.place;
		let word = self.cursor.word();
		let ends = self.cursor.byte().is_none_or(|next| {
			next.is_ascii_whitespace() || matches!(next, b';' | b')' | b'&' | b'|' | b'(' | b'`')
		});
		self.place = Place::Word;
		if !ends || place == Place::Word {
			return;
		}
		let is_command = place == Place::Command;
		let command = self.command();
		match word {
			b"esac" => command.case_depth = command.case_depth.saturating_sub(1),
			b"case" if is_command => command.case_depth = command.case_depth.saturating_add(1),
			_ if is_command && COMMAND_PREFIX_LIST.contains(&word) => {
				self.cursor.skip_while(is_blank);
				self.place = Place::Command;
			}
			_ => {}
		}
	}
}

pub(in crate::no_comment) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let mut lexer = Lexer::new(Cursor::new(content));
	lexer.read();
	lexer.comment_list
}
