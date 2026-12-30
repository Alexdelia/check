use std::iter::Peekable;
use std::str::CharIndices;

use serde_json::Value;

const COMMENT_START_LIST: [&str; 2] = [" #", "\t#"];
const QUOTE_LIST: [char; 2] = ['"', '\''];
const SIGN_LIST: [char; 11] = ['&', '*', '!', '|', '>', '{', '[', '%', '@', '#', '`'];

type LetterIter<'text> = Peekable<CharIndices<'text>>;

pub(super) fn is_item(text: &str) -> bool {
	text == "-" || text.starts_with("- ")
}

pub(super) fn is_quoted(text: &str) -> bool {
	text.starts_with(QUOTE_LIST)
}

pub(super) fn is_sign(text: &str) -> bool {
	text.starts_with(SIGN_LIST)
}

pub(super) fn key(line: &str) -> Option<(String, usize)> {
	let (name, end) = if is_quoted(line) {
		quoted(line)?
	} else if is_sign(line) {
		return None;
	} else {
		let text = plain(line);
		let end = text
			.match_indices(':')
			.map(|(index, _)| index)
			.find(|index| {
				let after = text.get(index.saturating_add(1)..).unwrap_or_default();
				after.is_empty() || after.starts_with([' ', '\t'])
			})?;
		(text.get(..end)?.trim().to_owned(), end)
	};
	let rest = line.get(end..)?;
	let after = rest.trim_start().strip_prefix(':')?;
	(after.is_empty() || after.starts_with([' ', '\t']))
		.then(|| (name, line.len().saturating_sub(after.len())))
}

pub(super) fn plain(line: &str) -> &str {
	let end = COMMENT_START_LIST
		.iter()
		.filter_map(|start| line.find(start))
		.min();
	line.get(..end.unwrap_or(line.len()))
		.unwrap_or_default()
		.trim_end()
}

pub(super) fn plain_value(text: &str) -> Value {
	match text {
		"true" | "True" | "TRUE" | "yes" | "Yes" | "YES" | "on" | "On" | "ON" => Value::Bool(true),
		"false" | "False" | "FALSE" | "no" | "No" | "NO" | "off" | "Off" | "OFF" => {
			Value::Bool(false)
		}
		"" | "null" | "Null" | "NULL" | "~" => Value::Null,
		_ => text
			.parse::<i64>()
			.map_or_else(|_| Value::String(text.to_owned()), Value::from),
	}
}

pub(super) fn quoted(text: &str) -> Option<(String, usize)> {
	let mut letter_iter = text.char_indices().peekable();
	let (_, open) = letter_iter
		.next()
		.filter(|(_, letter)| QUOTE_LIST.contains(letter))?;
	let mut found = String::new();
	let mut kept = 0_usize;
	while let Some((index, letter)) = letter_iter.next() {
		if letter == open {
			let is_doubled =
				open == '\'' && letter_iter.next_if(|(_, next)| *next == open).is_some();
			if !is_doubled {
				return Some((found, index.saturating_add(1)));
			}
			found.push(open);
		} else if letter == '\\' && open == '"' {
			found.push_str(&escaped(&mut letter_iter)?);
			kept = found.len();
		} else if letter == '\n' {
			let end = found.trim_end_matches([' ', '\t', '\r']).len().max(kept);
			found.truncate(end);
			found.push_str(&folded(&mut letter_iter));
		} else {
			found.push(letter);
		}
	}
	None
}

pub(super) fn folded(letter_iter: &mut LetterIter<'_>) -> String {
	let mut line_count = 0_usize;
	while let Some((_, letter)) = letter_iter.next_if(|(_, next)| next.is_whitespace()) {
		if letter == '\n' {
			line_count = line_count.saturating_add(1);
		}
	}
	if line_count == 0 {
		" ".to_owned()
	} else {
		"\n".repeat(line_count)
	}
}

fn code_point(letter_iter: &mut LetterIter<'_>, size: usize) -> Option<char> {
	let mut code = 0_u32;
	for _ in 0..size {
		let (_, letter) = letter_iter.next()?;
		code = code.checked_mul(16)?.checked_add(letter.to_digit(16)?)?;
	}
	char::from_u32(code)
}

fn escaped(letter_iter: &mut LetterIter<'_>) -> Option<String> {
	let (_, letter) = letter_iter.next()?;
	let found = match letter {
		'\n' => {
			while letter_iter
				.next_if(|(_, next)| matches!(next, ' ' | '\t'))
				.is_some()
			{}
			return Some(String::new());
		}
		'"' | '\\' | '/' | ' ' | '\t' => letter,
		'0' => '\0',
		'a' => '\u{7}',
		'b' => '\u{8}',
		't' => '\t',
		'n' => '\n',
		'v' => '\u{b}',
		'f' => '\u{c}',
		'r' => '\r',
		'e' => '\u{1b}',
		'x' => code_point(letter_iter, 2)?,
		'u' => code_point(letter_iter, 4)?,
		'U' => code_point(letter_iter, 8)?,
		_ => return None,
	};
	Some(found.to_string())
}
