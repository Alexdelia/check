use crate::regex_letter::LetterScope;
use crate::regex_reader::RegexReader;

const ASCII_CASE: &str = "holds the flags 'a' and 'i' for the same part, which check does not know";
const FLAG_LIST: [char; 6] = ['a', 'i', 'm', 's', 'u', 'x'];
const GROUP_START: &str = "holds a group '(?' of an unknown kind";
const KEPT_LIST: [char; 2] = ['i', 's'];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum LetterCase {
	Either,
	#[default]
	Exact,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RegexFlag {
	pub is_ascii: bool,
	pub is_by_line: bool,
	pub is_spaced: bool,
	pub letter_case: LetterCase,
}

impl RegexFlag {
	pub(crate) fn header(reader: &mut RegexReader<'_>) -> (Self, String) {
		let mut spaced = reader.clone();
		let (flag, kept) = Self::header_of(&mut spaced, true);
		if flag.is_spaced {
			*reader = spaced;
			return (flag, kept);
		}
		Self::header_of(reader, false)
	}

	fn header_of(reader: &mut RegexReader<'_>, is_spaced: bool) -> (Self, String) {
		let mut flag = Self::default();
		let mut kept = String::new();
		loop {
			if is_spaced {
				reader.skip_space();
			}
			let mut ahead = reader.clone();
			let is_group = ahead.take('(') && ahead.take('?');
			let letter_list = flag_letter_list(&mut ahead);
			if !is_group || letter_list.is_empty() || !ahead.take(')') {
				return (flag, kept);
			}
			flag.set(&letter_list, true);
			let engine_list = kept_text(&letter_list);
			if !engine_list.is_empty() {
				kept.extend(["(?", &engine_list, ")"]);
			}
			*reader = ahead;
		}
	}

	pub(crate) const fn scope(self, scope: LetterScope) -> LetterScope {
		if self.is_ascii {
			LetterScope::Ascii
		} else {
			scope
		}
	}

	pub(crate) fn scoped(&mut self, reader: &mut RegexReader<'_>) -> Result<String, String> {
		let added = flag_letter_list(reader);
		let removed = if reader.take('-') {
			let list = flag_letter_list(reader);
			if list.is_empty() || list.contains(['a', 'u']) {
				return Err(GROUP_START.to_owned());
			}
			list
		} else {
			String::new()
		};
		if !added.is_empty() && removed.is_empty() && reader.peek() == Some(')') {
			return Err(format!(
				"holds the flag '(?{added})' behind its start, where it has no meaning"
			));
		}
		if !reader.take(':') {
			return Err(GROUP_START.to_owned());
		}
		self.set(&added, true);
		self.set(&removed, false);
		self.verify()?;
		let sign = if kept_text(&removed).is_empty() {
			""
		} else {
			"-"
		};
		Ok(format!(
			"(?{added}{sign}{removed}:",
			added = kept_text(&added),
			removed = kept_text(&removed)
		))
	}

	fn set(&mut self, letter_list: &str, value: bool) {
		for letter in letter_list.chars() {
			match letter {
				'a' => self.is_ascii = value,
				'i' if value => self.letter_case = LetterCase::Either,
				'i' => self.letter_case = LetterCase::Exact,
				'm' => self.is_by_line = value,
				'u' => self.is_ascii = !value,
				'x' => self.is_spaced = value,
				_ => {}
			}
		}
	}

	pub(crate) fn verify(self) -> Result<(), String> {
		if self.is_ascii && self.letter_case == LetterCase::Either {
			return Err(ASCII_CASE.to_owned());
		}
		Ok(())
	}
}

fn flag_letter_list(reader: &mut RegexReader<'_>) -> String {
	let mut found = String::new();
	while let Some(letter) = reader.peek().filter(|letter| FLAG_LIST.contains(letter)) {
		found.push(letter);
		let _: Option<char> = reader.next();
	}
	found
}

fn kept_text(letter_list: &str) -> String {
	KEPT_LIST
		.into_iter()
		.filter(|&letter| letter_list.contains(letter))
		.collect()
}
