use crate::regex_letter::{LetterScope, escaped_letter, octal_letter, written};
use crate::regex_reader::RegexReader;

const BACKSPACE: char = '\u{8}';
const OPEN: &str = "holds a '[' that is not closed";
const RANGE_SIGN: char = '-';

enum Part {
	Letter(char),
	Set(String),
}

impl Part {
	const fn letter(&self) -> Option<char> {
		match self {
			Self::Letter(letter) => Some(*letter),
			Self::Set(_) => None,
		}
	}

	fn read(
		reader: &mut RegexReader<'_>,
		scope: LetterScope,
		letter: char,
	) -> Result<Self, String> {
		if letter != '\\' {
			return Ok(Self::Letter(letter));
		}
		let escaped = reader.next().ok_or(OPEN)?;
		if let Some(set) = scope.set(escaped) {
			return Ok(Self::Set(set));
		}
		match escaped {
			'b' => Ok(BACKSPACE),
			'0'..='7' => octal_letter(reader, escaped),
			_ => escaped_letter(reader, escaped),
		}
		.map(Self::Letter)
	}

	fn text(self) -> String {
		match self {
			Self::Letter(letter) => written(letter),
			Self::Set(set) => set,
		}
	}
}

pub(crate) fn class(reader: &mut RegexReader<'_>, scope: LetterScope) -> Result<String, String> {
	let mut found = "[".to_owned();
	if reader.take('^') {
		found.push('^');
	}
	let mut is_first = true;
	loop {
		let letter = reader.next().ok_or(OPEN)?;
		if letter == ']' && !is_first {
			found.push(']');
			return Ok(found);
		}
		is_first = false;
		let start = Part::read(reader, scope, letter)?;
		if !reader.take(RANGE_SIGN) {
			found.push_str(&start.text());
		} else if reader.peek() == Some(']') {
			found.push_str(&start.text());
			found.push_str(&written(RANGE_SIGN));
		} else {
			let last = reader.next().ok_or(OPEN)?;
			let end = Part::read(reader, scope, last)?;
			found.push_str(&range(&start, &end)?);
		}
	}
}

fn range(start: &Part, end: &Part) -> Result<String, String> {
	start
		.letter()
		.zip(end.letter())
		.filter(|(first, last)| first <= last)
		.map(|(first, last)| {
			format!(
				"{first}-{last}",
				first = written(first),
				last = written(last)
			)
		})
		.ok_or_else(|| "holds a range between [ and ] that ends before it starts".to_owned())
}
