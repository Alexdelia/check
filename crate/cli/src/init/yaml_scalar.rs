use serde_json::{Map, Value};

const COMMENT: char = '#';
const QUOTE_LIST: [char; 2] = ['"', '\''];
const UNSUPPORTED_START_LIST: [char; 8] = ['&', '*', '!', '|', '>', '{', '%', '@'];

pub(super) fn key_and_rest(text: &str) -> Option<(String, &str)> {
	let end = unquoted(text)
		.find(|&(index, letter)| {
			letter == ':'
				&& text
					.get(index.saturating_add(1)..)
					.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
		})
		.map(|(index, _)| index)?;
	let (key, rest) = text.split_at_checked(end)?;
	Some((plain_or_quoted(key.trim())?, rest.strip_prefix(':')?.trim()))
}

pub(super) fn scalar(text: &str) -> Option<Value> {
	if text == "{}" {
		return Some(Value::Object(Map::new()));
	}
	if let Some(inner) = text.strip_prefix('[') {
		return flow_list(inner.strip_suffix(']')?);
	}
	if text.starts_with(QUOTE_LIST) {
		return plain_or_quoted(text).map(Value::String);
	}
	if text.starts_with(UNSUPPORTED_START_LIST) {
		return None;
	}
	Some(match text {
		"true" => Value::Bool(true),
		"false" => Value::Bool(false),
		"null" | "~" => Value::Null,
		_ => text
			.parse::<i64>()
			.map_or_else(|_| Value::String(text.to_owned()), Value::from),
	})
}

pub(super) fn without_comment(line: &str) -> &str {
	unquoted(line)
		.find(|&(index, letter)| {
			letter == COMMENT
				&& line
					.get(..index)
					.is_some_and(|before| before.is_empty() || before.ends_with(' '))
		})
		.and_then(|(index, _)| line.get(..index))
		.unwrap_or(line)
}

fn double_quoted(inner: &str) -> Option<String> {
	serde_json::from_str(&format!("\"{inner}\"")).ok()
}

fn flow_list(inner: &str) -> Option<Value> {
	if inner.trim().is_empty() {
		return Some(Value::Array(Vec::new()));
	}
	let mut start = 0_usize;
	let mut part_list = Vec::new();
	for (index, _) in unquoted(inner).filter(|&(_, letter)| letter == ',') {
		part_list.push(inner.get(start..index)?);
		start = index.saturating_add(1);
	}
	part_list.push(inner.get(start..)?);
	part_list
		.into_iter()
		.map(str::trim)
		.filter(|part| !part.is_empty())
		.map(scalar)
		.collect::<Option<Vec<_>>>()
		.map(Value::Array)
}

fn plain_or_quoted(text: &str) -> Option<String> {
	if let Some(inner) = text.strip_prefix('"') {
		return double_quoted(inner.strip_suffix('"')?);
	}
	if let Some(inner) = text.strip_prefix('\'') {
		return Some(inner.strip_suffix('\'')?.replace("''", "'"));
	}
	Some(text.to_owned())
}

fn unquoted(text: &str) -> impl Iterator<Item = (usize, char)> {
	let mut quote = None;
	let mut before = ' ';
	text.char_indices().filter(move |&(_, letter)| {
		let last = before;
		before = if last == '\\' { ' ' } else { letter };
		match quote {
			Some(open) => {
				if letter == open && !(open == '"' && last == '\\') {
					quote = None;
				}
				false
			}
			None if QUOTE_LIST.contains(&letter) && matches!(last, ' ' | '[' | ',') => {
				quote = Some(letter);
				false
			}
			None => true,
		}
	})
}
