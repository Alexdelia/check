use std::iter::Peekable;
use std::str::Chars;

use serde_json::Value;

const BYTE_ORDER_MARK: char = '\u{feff}';

pub(super) fn parsed(text: &str) -> Option<Value> {
	let plain = plain_json(text.trim_start_matches(BYTE_ORDER_MARK));
	if plain.trim().is_empty() {
		return Some(Value::Null);
	}
	serde_json::from_str(&plain).ok()
}

pub(super) fn text_list(value: Option<&Value>) -> impl Iterator<Item = &str> {
	value_list(value).filter_map(Value::as_str)
}

pub(super) fn value_list(value: Option<&Value>) -> impl Iterator<Item = &Value> {
	value.and_then(Value::as_array).into_iter().flatten()
}

fn plain_json(text: &str) -> String {
	let mut plain = String::with_capacity(text.len());
	let mut held_comma = false;
	let mut rest = text.chars().peekable();
	while let Some(letter) = rest.next() {
		if letter == '/' && skipped_comment(&mut rest) {
			plain.push(' ');
			continue;
		}
		if letter.is_whitespace() {
			plain.push(letter);
			continue;
		}
		if held_comma && !matches!(letter, ']' | '}') {
			plain.push(',');
		}
		held_comma = letter == ',';
		if held_comma {
			continue;
		}
		plain.push(letter);
		if letter == '"' {
			push_string(&mut rest, &mut plain);
		}
	}
	plain
}

fn push_string(rest: &mut Peekable<Chars<'_>>, plain: &mut String) {
	while let Some(letter) = rest.next() {
		plain.push(letter);
		match letter {
			'"' => return,
			'\\' => plain.extend(rest.next()),
			_ => {}
		}
	}
}

fn skipped_comment(rest: &mut Peekable<Chars<'_>>) -> bool {
	match rest.peek() {
		Some('/') => {
			let _: Option<char> = rest.find(|&letter| letter == '\n');
			true
		}
		Some('*') => {
			let mut before = rest.next().map(|_| ' ');
			for letter in rest {
				if before == Some('*') && letter == '/' {
					break;
				}
				before = Some(letter);
			}
			true
		}
		_ => false,
	}
}
