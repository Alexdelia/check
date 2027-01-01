use crate::dart_text::DartText;

const BLOCK_CLOSE: &str = "*/";
const BLOCK_OPEN: &str = "/*";
const BYTE_ORDER_MARK: char = '\u{feff}';
const LINE_COMMENT: &str = "//";
const RAW_PREFIX: &str = "r";
const SCRIPT_MARK: &str = "#!";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DartToken<'text> {
	Broken,
	End,
	Sign(char),
	Text(Option<String>),
	Word(&'text str),
}

#[derive(Clone, Debug)]
pub(crate) struct DartLexer<'text> {
	rest: &'text str,
}

#[derive(Clone, Copy, Debug)]
enum Level {
	Brace,
	Text(DartText),
}

impl<'text> DartLexer<'text> {
	pub(crate) fn new(text: &'text str) -> Self {
		let rest = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
		let mut lexer = Self { rest };
		if rest.starts_with(SCRIPT_MARK) {
			lexer.skip_line();
		}
		lexer
	}

	pub(crate) fn next_token(&mut self) -> DartToken<'text> {
		if self.skip_blank().is_none() {
			return DartToken::Broken;
		}
		let Some(first) = self.rest.chars().next() else {
			return DartToken::End;
		};
		if let Some(opened) = DartText::opened(self.rest, false) {
			return self.text(opened);
		}
		let word = self.word();
		if word.is_empty() {
			self.skip(first.len_utf8());
			return DartToken::Sign(first);
		}
		match DartText::opened(self.rest, true) {
			Some(opened) if word == RAW_PREFIX => self.text(opened),
			_ => DartToken::Word(word),
		}
	}

	fn skip(&mut self, size: usize) {
		self.rest = self.rest.get(size..).unwrap_or_default();
	}

	fn skip_blank(&mut self) -> Option<()> {
		loop {
			self.rest = self.rest.trim_start_matches([' ', '\t', '\n', '\r']);
			if self.rest.starts_with(LINE_COMMENT) {
				self.skip_line();
			} else if self.rest.starts_with(BLOCK_OPEN) {
				self.skip_block()?;
			} else {
				return Some(());
			}
		}
	}

	fn skip_block(&mut self) -> Option<()> {
		let mut depth = 0_usize;
		loop {
			let at = self.rest.find(['*', '/'])?;
			self.skip(at);
			if self.rest.starts_with(BLOCK_OPEN) {
				depth = depth.saturating_add(1);
				self.skip(BLOCK_OPEN.len());
			} else if self.rest.starts_with(BLOCK_CLOSE) {
				depth = depth.saturating_sub(1);
				self.skip(BLOCK_CLOSE.len());
				if depth == 0 {
					return Some(());
				}
			} else {
				self.skip(1);
			}
		}
	}

	fn skip_code(&mut self, level_list: &mut Vec<Level>) -> Option<()> {
		self.skip_blank()?;
		let word = self.word();
		if let Some(opened) = DartText::opened(self.rest, word == RAW_PREFIX) {
			self.skip(opened.open_size());
			level_list.push(Level::Text(opened));
			return Some(());
		}
		if !word.is_empty() {
			return Some(());
		}
		let sign = self.rest.chars().next()?;
		self.skip(sign.len_utf8());
		match sign {
			'{' => level_list.push(Level::Brace),
			'}' => {
				let _: Option<Level> = level_list.pop();
			}
			_ => {}
		}
		Some(())
	}

	fn skip_inserted(&mut self, opened: DartText) -> Option<()> {
		let mut level_list = vec![Level::Text(opened)];
		while let Some(&level) = level_list.last() {
			let Level::Text(text) = level else {
				self.skip_code(&mut level_list)?;
				continue;
			};
			let end = text.end(self.rest)?;
			self.skip(end.size);
			if end.is_insertion {
				level_list.push(Level::Brace);
			} else {
				let _: Option<Level> = level_list.pop();
			}
		}
		Some(())
	}

	fn skip_line(&mut self) {
		let end = self.rest.find(['\n', '\r']).unwrap_or(self.rest.len());
		self.skip(end);
	}

	fn text(&mut self, opened: DartText) -> DartToken<'text> {
		self.skip(opened.open_size());
		let Some(end) = opened.end(self.rest) else {
			return DartToken::Broken;
		};
		if end.is_insertion {
			return self
				.skip_inserted(opened)
				.map_or(DartToken::Broken, |()| DartToken::Text(None));
		}
		let content = self.rest.get(..end.content).unwrap_or_default();
		self.skip(end.size);
		DartToken::Text(opened.value(content))
	}

	fn word(&mut self) -> &'text str {
		let end = self
			.rest
			.find(|letter: char| !(letter.is_ascii_alphanumeric() || matches!(letter, '_' | '$')))
			.unwrap_or(self.rest.len());
		let (word, rest) = self.rest.split_at_checked(end).unwrap_or(("", self.rest));
		self.rest = rest;
		word
	}
}
