use std::ffi::OsStr;
use std::path::Path;

use toml::{Table, Value};

const BYTE_ORDER_MARK: char = '\u{feff}';
const COMMENT_SIGN_LIST: [char; 2] = ['#', ';'];
const LIST_SIGN_LIST: [char; 2] = [',', '\n'];
const PATH_SIGN: char = '.';
const VALUE_SIGN_LIST: [char; 2] = ['=', ':'];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ConfigTable {
	Absent,
	Found(Table),
	Unread,
}

impl ConfigTable {
	pub(crate) const fn is_there(&self) -> bool {
		!matches!(self, Self::Absent)
	}

	pub(crate) fn names(&self, key_list: &[String]) -> bool {
		matches!(self, Self::Found(table) if key_list.iter().any(|key| {
			table.get(key).is_some_and(|value| !is_empty(value))
		}))
	}

	pub(crate) fn read(path: &Path, text: &str, table: Option<&str>) -> Self {
		let plain = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
		let parsed = match path.extension().and_then(OsStr::to_str) {
			Some("json") => serde_json::from_str::<Value>(plain).ok(),
			Some("toml") => plain.parse::<Table>().ok().map(Value::Table),
			_ => return of_section(plain, table),
		};
		let Some(document) = parsed else {
			return Self::Unread;
		};
		table
			.into_iter()
			.flat_map(|name| name.split(PATH_SIGN))
			.try_fold(&document, |found, part| found.get(part))
			.map_or(Self::Absent, |found| {
				Self::Found(found.as_table().cloned().unwrap_or_default())
			})
	}

	pub(crate) fn text_list(&self, key: &str) -> Vec<String> {
		let Self::Found(table) = self else {
			return Vec::new();
		};
		match table.get(key) {
			Some(Value::String(text)) => vec![text.clone()],
			Some(Value::Array(element_list)) => element_list
				.iter()
				.filter_map(|element| element.as_str().map(str::to_owned))
				.collect(),
			_ => Vec::new(),
		}
	}
}

fn is_empty(value: &Value) -> bool {
	match value {
		Value::Array(element_list) => element_list.is_empty(),
		Value::String(text) => text
			.trim_matches(|sign: char| sign.is_whitespace() || LIST_SIGN_LIST.contains(&sign))
			.is_empty(),
		Value::Boolean(_)
		| Value::Datetime(_)
		| Value::Float(_)
		| Value::Integer(_)
		| Value::Table(_) => false,
	}
}

fn of_section(text: &str, table: Option<&str>) -> ConfigTable {
	let mut found = Table::new();
	let mut is_there = table.is_none();
	let mut is_inside = is_there;
	let mut last_key = None;
	for line in text.lines() {
		let trimmed = line.trim();
		if trimmed.is_empty() || trimmed.starts_with(COMMENT_SIGN_LIST) {
			continue;
		}
		let is_continued = line.starts_with(char::is_whitespace) && last_key.is_some();
		if let Some(name) = section_name(trimmed).filter(|_| !is_continued) {
			is_inside = table.is_none_or(|wanted| is_named(name, wanted));
			is_there |= is_inside;
			last_key = None;
		} else if is_continued {
			if let Some(Value::String(value)) = last_key
				.as_ref()
				.filter(|_| is_inside)
				.and_then(|key: &String| found.get_mut(key))
			{
				value.push('\n');
				value.push_str(trimmed);
			}
		} else {
			let (key, value) = trimmed.split_once(VALUE_SIGN_LIST).unwrap_or((trimmed, ""));
			let name = key.trim().to_owned();
			if is_inside {
				drop(found.insert(name.clone(), Value::String(value.trim().to_owned())));
			}
			last_key = Some(name);
		}
	}
	if is_there {
		ConfigTable::Found(found)
	} else {
		ConfigTable::Absent
	}
}

fn is_named(name: &str, wanted: &str) -> bool {
	name.strip_prefix(wanted)
		.is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
}

fn section_name(line: &str) -> Option<&str> {
	let inner = line.strip_prefix('[')?;
	inner.rsplit_once(']').map(|(name, _)| name.trim())
}
