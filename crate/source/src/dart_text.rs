use std::str::Chars;

const INSERTION_SIZE: usize = 2;
const LONG_CODE: usize = 4;
const LONG_SIZE: usize = 3;
const SHORT_CODE: usize = 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DartText {
	is_long: bool,
	is_raw: bool,
	quote: char,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TextEnd {
	pub content: usize,
	pub is_insertion: bool,
	pub size: usize,
}

impl DartText {
	fn close(self) -> String {
		String::from(self.quote).repeat(self.open_size())
	}

	pub(crate) fn end(self, text: &str) -> Option<TextEnd> {
		let close = self.close();
		let mut at = 0_usize;
		loop {
			let rest = text.get(at..)?;
			let step = rest.find([self.quote, '\\', '$', '\n', '\r'])?;
			at = at.saturating_add(step);
			let found = text.get(at..)?;
			if found.starts_with(&close) {
				return Some(TextEnd {
					content: at,
					is_insertion: false,
					size: at.saturating_add(close.len()),
				});
			}
			if !self.is_raw && found.starts_with("${") {
				return Some(TextEnd {
					content: at,
					is_insertion: true,
					size: at.saturating_add(INSERTION_SIZE),
				});
			}
			let mut letter_iterator = found.chars();
			let first = letter_iterator.next()?;
			if !self.is_long && matches!(first, '\n' | '\r') {
				return None;
			}
			at = at.saturating_add(first.len_utf8());
			if first == '\\' && !self.is_raw {
				at = at.saturating_add(letter_iterator.next()?.len_utf8());
			}
		}
	}

	pub(crate) const fn open_size(self) -> usize {
		if self.is_long { LONG_SIZE } else { 1 }
	}

	pub(crate) fn opened(text: &str, is_raw: bool) -> Option<Self> {
		let quote = text
			.chars()
			.next()
			.filter(|letter| matches!(letter, '\'' | '"'))?;
		let mut opened = Self {
			is_long: true,
			is_raw,
			quote,
		};
		opened.is_long = text.starts_with(&opened.close());
		Some(opened)
	}

	pub(crate) fn value(self, content: &str) -> Option<String> {
		let text = if self.is_long {
			without_blank_line(content)
		} else {
			content
		};
		if self.is_raw {
			return Some(text.to_owned());
		}
		let mut value = String::with_capacity(text.len());
		let mut letter_iterator = text.chars();
		while let Some(letter) = letter_iterator.next() {
			match letter {
				'$' => return None,
				'\\' => value.push(escaped(&mut letter_iterator)?),
				_ => value.push(letter),
			}
		}
		Some(value)
	}
}

fn code(letter_iterator: &mut Chars<'_>, size: usize) -> Option<char> {
	let rest = letter_iterator.as_str();
	let digit_list = rest.get(..size)?;
	*letter_iterator = rest.get(size..)?.chars();
	char::from_u32(u32::from_str_radix(digit_list, 16).ok()?)
}

fn escaped(letter_iterator: &mut Chars<'_>) -> Option<char> {
	Some(match letter_iterator.next()? {
		'b' => '\u{8}',
		'f' => '\u{c}',
		'n' => '\n',
		'r' => '\r',
		't' => '\t',
		'u' => {
			let rest = letter_iterator.as_str();
			let Some(inside) = rest.strip_prefix('{') else {
				return code(letter_iterator, LONG_CODE);
			};
			let (digit_list, after) = inside.split_once('}')?;
			*letter_iterator = after.chars();
			char::from_u32(u32::from_str_radix(digit_list, 16).ok()?)?
		}
		'v' => '\u{b}',
		'x' => return code(letter_iterator, SHORT_CODE),
		other => other,
	})
}

fn without_blank_line(content: &str) -> &str {
	content
		.split_once('\n')
		.filter(|(first, _)| first.trim().is_empty())
		.map_or(content, |(_, rest)| rest)
}
