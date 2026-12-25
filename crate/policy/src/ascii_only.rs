use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::file_name::has_suffix;
use crate::line::{Line, line_list};
use crate::locator::{Location, column_after};
use crate::violation::Violation;

static LATIN_LETTER: LazyLock<Option<Regex>> =
	LazyLock::new(|| Regex::new(r"^[\p{Latin}&&\p{L}]$").ok());

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if content.is_ascii() {
		return Vec::new();
	}
	let latin_allowed = has_suffix(path, ".md");
	line_list(content)
		.filter(|line| !line.body.is_ascii())
		.filter_map(|line| first_refused(&line, latin_allowed))
		.collect()
}

fn first_refused(line: &Line<'_>, latin_allowed: bool) -> Option<Violation> {
	let mut passed = 0_usize;
	for chunk in line.body.utf8_chunks() {
		let refused = chunk
			.valid()
			.char_indices()
			.find(|entry| !is_accepted(entry.1, latin_allowed));
		if let Some((index, character)) = refused {
			let code = u32::from(character);
			let message = format!("non-ASCII character U+{code:04X}");
			return Some(violation(line, passed.saturating_add(index), message));
		}
		passed = passed.saturating_add(chunk.valid().len());
		if let Some(byte) = chunk.invalid().first() {
			return Some(violation(
				line,
				passed,
				format!("invalid UTF-8 byte 0x{byte:02X}"),
			));
		}
	}
	None
}

fn violation(line: &Line<'_>, offset: usize, message: String) -> Violation {
	let location = Location {
		column: column_after(line.body.get(..offset).unwrap_or_default()),
		line: line.number,
	};
	Violation::at(location, message)
}

fn is_accepted(character: char, latin_allowed: bool) -> bool {
	character.is_ascii() || (latin_allowed && is_latin_letter(character))
}

fn is_latin_letter(character: char) -> bool {
	let mut buffer = [0; 4];
	LATIN_LETTER
		.as_ref()
		.is_some_and(|letter| letter.is_match(character.encode_utf8(&mut buffer)))
}
