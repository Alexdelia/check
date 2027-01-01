use std::str::Chars;

const COMMENT_SIGN: char = '#';
const LINE_END: char = '\n';
const SPACE_LIST: [char; 6] = [' ', '\t', '\n', '\r', '\u{b}', '\u{c}'];

#[derive(Clone, Debug)]
pub(crate) struct RegexReader<'text> {
	rest: Chars<'text>,
}

impl<'text> RegexReader<'text> {
	pub(crate) fn digits(&mut self, limit: usize, radix: u32) -> String {
		let mut found = String::new();
		while found.len() < limit
			&& let Some(digit) = self.peek().filter(|letter| letter.is_digit(radix))
		{
			found.push(digit);
			let _: Option<char> = self.next();
		}
		found
	}

	pub(crate) fn new(text: &'text str) -> Self {
		Self { rest: text.chars() }
	}

	pub(crate) fn next(&mut self) -> Option<char> {
		self.rest.next()
	}

	pub(crate) fn peek(&self) -> Option<char> {
		self.rest.clone().next()
	}

	pub(crate) fn skip_space(&mut self) {
		while let Some(letter) = self.peek() {
			if letter == COMMENT_SIGN {
				let _: Option<char> = self.rest.find(|&inner| inner == LINE_END);
			} else if SPACE_LIST.contains(&letter) {
				let _: Option<char> = self.next();
			} else {
				return;
			}
		}
	}

	pub(crate) fn take(&mut self, wanted: char) -> bool {
		let is_next = self.peek() == Some(wanted);
		if is_next {
			let _: Option<char> = self.next();
		}
		is_next
	}

	pub(crate) fn until(&mut self, end: char) -> Option<&'text str> {
		let (found, rest) = self.rest.as_str().split_once(end)?;
		self.rest = rest.chars();
		Some(found)
	}
}
