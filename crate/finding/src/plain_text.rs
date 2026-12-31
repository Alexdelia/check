use std::iter::Peekable;
use std::str::Chars;

use crate::binary_output::binary_note;
use crate::byte_text;

const BELL: char = '\u{7}';
const ESCAPE: char = '\u{1b}';
const STRING_LIMIT: usize = 4096;

#[derive(Default)]
struct Screen {
	line: String,
	overwrites: bool,
	text: String,
}

impl Screen {
	fn end_line(&mut self) {
		self.text.push_str(&self.line);
		self.text.push('\n');
		self.line.clear();
		self.overwrites = false;
	}

	fn erase(&mut self, whole_line: bool) {
		if whole_line || self.overwrites {
			self.line.clear();
			self.overwrites = false;
		}
	}

	fn finish(mut self) -> String {
		self.text.push_str(&self.line);
		self.text.truncate(self.text.trim_end().len());
		self.text
	}

	fn write(&mut self, character: char) {
		if self.overwrites {
			self.line.clear();
			self.overwrites = false;
		}
		self.line.push(character);
	}
}

const fn is_final(character: char) -> bool {
	matches!(character, '@'..='~')
}

const fn is_intermediate(character: char) -> bool {
	matches!(character, ' '..='/')
}

fn is_plain(text: &str) -> bool {
	!text.contains(|character: char| character.is_control() && !matches!(character, '\n' | '\t'))
}

const fn is_parameter(character: char) -> bool {
	matches!(character, '0'..='?')
}

pub(crate) fn plain(text: &str) -> String {
	let mut screen = Screen::default();
	let mut rest = text.chars().peekable();
	while let Some(character) = rest.next() {
		match character {
			'\n' => screen.end_line(),
			'\r' => screen.overwrites = true,
			ESCAPE => read_escape(&mut rest, &mut screen),
			_ if character.is_control() && character != '\t' => {}
			_ => screen.write(character),
		}
	}
	screen.finish()
}

pub(crate) fn plain_owned(byte_list: Vec<u8>) -> String {
	if let Some(note) = binary_note(&byte_list) {
		return note;
	}
	match String::from_utf8(byte_list) {
		Ok(mut text) if is_plain(&text) => {
			text.truncate(text.trim_end().len());
			text
		}
		Ok(text) => plain(&text),
		Err(broken) => plain(&byte_text::decode(broken.as_bytes())),
	}
}

pub(crate) fn plain_byte_list(byte_list: &[u8]) -> String {
	binary_note(byte_list).unwrap_or_else(|| plain(&byte_text::decode(byte_list)))
}

#[must_use]
pub fn plain_text(byte_list: &[u8]) -> String {
	byte_text::readable(&plain_byte_list(byte_list))
}

fn read_control_sequence(rest: &mut Peekable<Chars<'_>>, screen: &mut Screen) {
	let mut parameter = String::new();
	while let Some(character) = rest.next_if(|next| is_parameter(*next)) {
		parameter.push(character);
	}
	while rest.next_if(|next| is_intermediate(*next)).is_some() {}
	if rest.next_if(|next| is_final(*next)) == Some('K') {
		screen.erase(parameter == "2");
	}
}

fn read_escape(rest: &mut Peekable<Chars<'_>>, screen: &mut Screen) {
	if rest.next_if_eq(&'[').is_some() {
		read_control_sequence(rest, screen);
	} else if rest
		.next_if(|next| matches!(next, ']' | 'P' | 'X' | '^' | '_'))
		.is_some()
	{
		skip_string(rest);
	} else {
		while rest.next_if(|next| is_intermediate(*next)).is_some() {}
		let _: Option<char> = rest.next_if(|next| matches!(next, '0'..='~'));
	}
}

fn skip_string(rest: &mut Peekable<Chars<'_>>) {
	let mut ahead = rest.clone();
	for _ in 0..STRING_LIMIT {
		match ahead.next() {
			Some(BELL) => {
				*rest = ahead;
				return;
			}
			Some(ESCAPE) => {
				if ahead.next_if_eq(&'\\').is_some() {
					*rest = ahead;
				}
				return;
			}
			Some('\n') | None => return,
			Some(_) => {}
		}
	}
}
