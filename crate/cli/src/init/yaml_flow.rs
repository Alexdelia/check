use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::yaml_merge::put;
use super::yaml_scalar::{folded, is_quoted, plain_value, quoted};

const END_LIST: [char; 5] = [',', '[', ']', '{', '}'];

pub(super) type AnchorMap = BTreeMap<String, Value>;

struct Flow<'text> {
	anchor_map: &'text AnchorMap,
	rest: &'text str,
}

impl Flow<'_> {
	fn list(&mut self) -> Option<Value> {
		let mut list = Vec::new();
		while !self.takes(']') {
			list.push(self.value()?);
			if !self.takes(',') && !self.starts(']') {
				return None;
			}
		}
		Some(Value::Array(list))
	}

	fn map(&mut self) -> Option<Value> {
		let mut map = Map::new();
		while !self.takes('}') {
			self.skip_blank();
			let key = if is_quoted(self.rest) {
				self.quoted()?
			} else {
				self.plain()?
			};
			let has_value = self.takes(':') && !self.starts(',') && !self.starts('}');
			let value = if has_value {
				self.value()?
			} else {
				Value::Null
			};
			put(&mut map, key, value)?;
			if !self.takes(',') && !self.starts('}') {
				return None;
			}
		}
		Some(Value::Object(map))
	}

	fn plain(&mut self) -> Option<String> {
		let mut letter_iter = self.rest.char_indices().peekable();
		let mut found = String::new();
		let mut end = self.rest.len();
		while let Some((index, letter)) = letter_iter.next() {
			let after = letter_iter.peek().map_or(' ', |&(_, next)| next);
			let is_key_end = letter == ':' && (after.is_whitespace() || END_LIST.contains(&after));
			let is_comment = letter == '#' && found.ends_with([' ', '\t']);
			if END_LIST.contains(&letter) || is_key_end || is_comment {
				end = index;
				break;
			}
			if letter == '\n' {
				found.truncate(found.trim_end().len());
				found.push_str(&folded(&mut letter_iter));
			} else {
				found.push(letter);
			}
		}
		self.rest = self.rest.get(end..)?;
		let text = found.trim();
		(!text.is_empty()).then(|| text.to_owned())
	}

	fn quoted(&mut self) -> Option<String> {
		let (text, size) = quoted(self.rest)?;
		self.rest = self.rest.get(size..)?;
		Some(text)
	}

	fn skip_blank(&mut self) {
		loop {
			self.rest = self.rest.trim_start();
			if !self.rest.starts_with('#') {
				break;
			}
			self.rest = self.rest.split_once('\n').map_or("", |(_, rest)| rest);
		}
	}

	fn starts(&mut self, sign: char) -> bool {
		self.skip_blank();
		self.rest.starts_with(sign)
	}

	fn takes(&mut self, sign: char) -> bool {
		self.skip_blank();
		self.rest.strip_prefix(sign).is_some_and(|rest| {
			self.rest = rest;
			true
		})
	}

	fn value(&mut self) -> Option<Value> {
		if self.takes('[') {
			return self.list();
		}
		if self.takes('{') {
			return self.map();
		}
		if is_quoted(self.rest) {
			return self.quoted().map(Value::String);
		}
		if self.takes('*') {
			let name = self.plain()?;
			return self.anchor_map.get(&name).cloned();
		}
		if self.rest.starts_with(['&', '!', '|', '>', '%', '@', '`']) {
			return None;
		}
		self.plain().map(|text| plain_value(&text))
	}
}

pub(super) fn flow_value(text: &str, anchor_map: &AnchorMap) -> Option<(Value, usize)> {
	let mut flow = Flow {
		anchor_map,
		rest: text,
	};
	let value = flow.value()?;
	Some((value, text.len().saturating_sub(flow.rest.len())))
}
