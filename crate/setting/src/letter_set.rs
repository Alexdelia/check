use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::bytes::{RegexSet, RegexSetBuilder};

const NEGATED_CLASS: &str = "[^";

#[derive(Clone, Debug, Default)]
pub struct LetterSet {
	byte: GlobSet,
	letter: RegexSet,
}

impl LetterSet {
	pub(crate) fn build<'glob>(
		glob_list: impl Iterator<Item = &'glob Glob>,
	) -> Result<Self, String> {
		let mut byte = GlobSetBuilder::new();
		let mut letter_list = Vec::new();
		for glob in glob_list {
			letter_list.push(letter_regex(glob.regex()));
			let _: &mut _ = byte.add(glob.clone());
		}
		if letter_list.is_empty() {
			return Ok(Self::default());
		}
		Ok(Self {
			byte: byte.build().map_err(|error| error.to_string())?,
			letter: RegexSetBuilder::new(letter_list)
				.dot_matches_new_line(true)
				.build()
				.map_err(|error| error.to_string())?,
		})
	}

	#[must_use]
	pub fn matches(&self, path: &Path) -> bool {
		if self.byte.is_empty() {
			return false;
		}
		if path.to_str().is_some() {
			self.letter.is_match(path.as_os_str().as_bytes())
		} else {
			self.byte.is_match(path)
		}
	}
}

fn class_length(text: &str) -> usize {
	let mut escaped = false;
	for (at, letter) in text.char_indices() {
		if letter == ']' && !escaped {
			return at.saturating_add(1);
		}
		escaped = letter == '\\' && !escaped;
	}
	text.len()
}

fn letter_regex(regex: &str) -> String {
	let mut part_list = regex.split(NEGATED_CLASS);
	let mut found = part_list.next().unwrap_or_default().to_owned();
	for part in part_list {
		let (class, rest) = part
			.split_at_checked(class_length(part))
			.unwrap_or((part, ""));
		if rest.starts_with('*') {
			found.push_str(NEGATED_CLASS);
			found.push_str(class);
		} else {
			found.push_str("(?u:");
			found.push_str(NEGATED_CLASS);
			found.push_str(class);
			found.push(')');
		}
		found.push_str(rest);
	}
	found
}
