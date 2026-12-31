use crate::literal::unescaped;
use crate::token::Token;

const BLOCK_CLOSING: &str = "*/";
const BLOCK_DOCUMENTATION_LIST: [&str; 2] = ["/**", "/*!"];
const BLOCK_OPENING: &str = "/*";
const BYTE_ORDER_MARK: char = '\u{feff}';
const ESCAPED_PREFIX_LIST: [&str; 2] = ["b", "c"];
const LINE_DOCUMENTATION_LIST: [&str; 2] = ["///", "//!"];
const LINE_OPENING: &str = "//";
const PLAIN_BLOCK_LIST: [&str; 2] = ["/***", "/**/"];
const PLAIN_LINE: &str = "////";
const RAW_NAME: &str = "r";
const RAW_PREFIX_LIST: [&str; 3] = ["br", "cr", RAW_NAME];
const SHELL_OPENING: &str = "#!";

#[derive(Debug)]
pub(crate) struct Lexer<'text> {
	pub rest: &'text str,
	pub token_list: Vec<Token>,
}

impl<'text> Lexer<'text> {
	fn block_comment(&mut self) {
		let mut depth = 0_usize;
		let mut end = 0_usize;
		loop {
			let after = self.rest.get(end..).unwrap_or_default();
			if after.is_empty() {
				break;
			}
			if after.starts_with(BLOCK_OPENING) {
				depth = depth.saturating_add(1);
				end = end.saturating_add(BLOCK_OPENING.len());
			} else if after.starts_with(BLOCK_CLOSING) {
				depth = depth.saturating_sub(1);
				end = end.saturating_add(BLOCK_CLOSING.len());
				if depth == 0 {
					break;
				}
			} else {
				end = end.saturating_add(after.chars().next().map_or(1, char::len_utf8));
			}
		}
		let comment = self.taken(end);
		let is_plain = PLAIN_BLOCK_LIST
			.iter()
			.any(|start| comment.starts_with(start));
		let documentation = BLOCK_DOCUMENTATION_LIST
			.iter()
			.find_map(|start| comment.strip_prefix(start))
			.filter(|_| !is_plain);
		for line in documentation.unwrap_or_default().lines() {
			let text = line.trim_start().strip_prefix('*').unwrap_or(line);
			self.token_list.push(Token::Documentation(
				text.trim_end_matches(BLOCK_CLOSING).to_owned(),
			));
		}
	}

	fn letter_or_lifetime(&mut self) {
		let after = self.rest.get(1..).unwrap_or_default();
		let mut letter_iterator = after.chars();
		let first = letter_iterator.next();
		let end = if first == Some('\\') {
			after
				.get(2..)
				.and_then(|text| text.find(['\'', '\n']))
				.map_or(after.len(), |at| at.saturating_add(3))
		} else if letter_iterator.next() == Some('\'') {
			first.map_or(0, char::len_utf8).saturating_add(1)
		} else {
			0
		};
		let _: &str = self.taken(end.saturating_add(1));
	}

	fn line_comment(&mut self) {
		let line = self.taken(self.rest.find('\n').unwrap_or(self.rest.len()));
		if line.starts_with(PLAIN_LINE) {
			return;
		}
		self.token_list.extend(
			LINE_DOCUMENTATION_LIST
				.iter()
				.find_map(|start| line.strip_prefix(start))
				.map(|text| Token::Documentation(text.to_owned())),
		);
	}

	pub(crate) fn new(text: &'text str) -> Self {
		let code = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
		Self::opened(without_shell_line(code))
	}

	pub(crate) fn next(&mut self) -> bool {
		self.rest = self.rest.trim_start();
		let Some(letter) = self.rest.chars().next() else {
			return false;
		};
		if self.rest.starts_with(LINE_OPENING) {
			self.line_comment();
		} else if self.rest.starts_with(BLOCK_OPENING) {
			self.block_comment();
		} else if letter == '"' {
			self.string();
		} else if letter == '\'' {
			self.letter_or_lifetime();
		} else if is_word_letter(letter) {
			self.word();
		} else {
			let _: &str = self.taken(letter.len_utf8());
			self.token_list.push(Token::Sign(letter));
		}
		true
	}

	const fn opened(rest: &'text str) -> Self {
		Self {
			rest,
			token_list: Vec::new(),
		}
	}

	fn raw_string(&mut self, hash_count: usize) {
		let _: &str = self.taken(hash_count.saturating_add(1));
		let closing = format!("\"{hash}", hash = "#".repeat(hash_count));
		let end = self.rest.find(&closing).unwrap_or(self.rest.len());
		let text = self.taken(end).to_owned();
		let _: &str = self.taken(closing.len());
		self.token_list.push(Token::Literal(text));
	}

	fn string(&mut self) {
		let _: &str = self.taken(1);
		let mut is_escaped = false;
		let end = self
			.rest
			.find(|letter| {
				let is_end = letter == '"' && !is_escaped;
				is_escaped = letter == '\\' && !is_escaped;
				is_end
			})
			.unwrap_or(self.rest.len());
		let text = unescaped(self.taken(end));
		let _: &str = self.taken(1);
		self.token_list.push(Token::Literal(text));
	}

	fn taken(&mut self, length: usize) -> &'text str {
		let (taken, rest) = self
			.rest
			.split_at_checked(length)
			.unwrap_or((self.rest, ""));
		self.rest = rest;
		taken
	}

	fn word(&mut self) {
		let end = self
			.rest
			.find(|letter| !is_word_letter(letter))
			.unwrap_or(self.rest.len());
		let word = self.taken(end);
		let hash_count = self
			.rest
			.chars()
			.take_while(|letter| *letter == '#')
			.count();
		let opens_string = self
			.rest
			.get(hash_count..)
			.is_some_and(|after| after.starts_with('"'));
		if opens_string && RAW_PREFIX_LIST.contains(&word) {
			self.raw_string(hash_count);
		} else if word == RAW_NAME && hash_count == 1 {
			let _: &str = self.taken(1);
		} else if !(opens_string && hash_count == 0 && ESCAPED_PREFIX_LIST.contains(&word)) {
			self.token_list.push(Token::Word(word.to_owned()));
		} else {
			self.string();
		}
	}
}

pub(crate) fn token_list(text: &str) -> Vec<Token> {
	let mut lexer = Lexer::new(text);
	while lexer.next() {}
	lexer.token_list
}

fn is_word_letter(letter: char) -> bool {
	letter == '_' || letter.is_alphanumeric()
}

fn without_shell_line(text: &str) -> &str {
	let Some(line) = text.strip_prefix(SHELL_OPENING) else {
		return text;
	};
	let mut lexer = Lexer::opened(line);
	while lexer.token_list.is_empty() && lexer.next() {}
	if lexer
		.token_list
		.first()
		.is_some_and(|token| token.is_sign('['))
	{
		return text;
	}
	line.find('\n')
		.and_then(|end| line.get(end..))
		.unwrap_or_default()
}
