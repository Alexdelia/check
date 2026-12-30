use serde_json::{Map, Value};

use super::yaml_block::{BlockHeader, indent_of};
use super::yaml_cursor::Cursor;
use super::yaml_flow::{AnchorMap, flow_value};
use super::yaml_holder::Holder;
use super::yaml_merge::put;
use super::yaml_scalar::{is_item, is_quoted, is_sign, key, plain, plain_value};

const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LostText {
	pub cause: String,
	pub text: String,
}

#[derive(Debug)]
struct Reader<'text> {
	anchor_map: AnchorMap,
	cursor: Cursor<'text>,
	lost_list: Vec<LostText>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct YamlReading {
	pub lost_list: Vec<LostText>,
	pub value: Value,
}

impl<'text> Reader<'text> {
	fn aliased(&mut self) -> Result<Value, String> {
		let place = self.cursor;
		let name = plain(self.cursor.line()).trim_start_matches('*');
		let value = self.anchor_map.get(name).cloned();
		self.cursor.skip_line();
		value.ok_or_else(|| place.unread())
	}

	fn anchored(&mut self, holder: Holder) -> Result<Value, String> {
		let line = self.cursor.line();
		let word = line.split_whitespace().next().unwrap_or_default();
		self.cursor.advance(word.len());
		let value = self.held(holder)?;
		drop(
			self.anchor_map
				.insert(word.trim_start_matches('&').to_owned(), value.clone()),
		);
		Ok(value)
	}

	fn block(&mut self, holder: Holder) -> Result<Value, String> {
		self.cursor.skip_blank();
		let line = self.cursor.line();
		let column = self.cursor.column();
		if self.cursor.is_end() {
			return Ok(Value::Null);
		}
		if is_item(line) && column >= holder.item_indent {
			return self.sequence(column, holder.needed);
		}
		if column <= holder.indent {
			return Ok(Value::Null);
		}
		if key(line).is_some() {
			return self.mapping(column);
		}
		self.inline(holder)
	}

	fn block_text(&mut self, header: BlockHeader, indent: usize) -> Value {
		let mut body = Vec::new();
		self.cursor.skip_line();
		while !self.cursor.is_end() {
			let line = self.cursor.line();
			if !line.trim().is_empty() && indent_of(line) <= indent {
				break;
			}
			body.push(line);
			self.cursor.skip_line();
		}
		Value::from(header.text(&body))
	}

	fn entry(&mut self, name: &str, size: usize, indent: usize) -> Result<Value, String> {
		self.cursor.advance(size);
		let value = self.held(Holder::of_key(name, indent))?;
		self.verify_end(indent)?;
		Ok(value)
	}

	fn flow(&mut self) -> Result<Value, String> {
		let place = self.cursor;
		let (value, size) =
			flow_value(self.cursor.rest(), &self.anchor_map).ok_or_else(|| place.unread())?;
		self.cursor.advance(size);
		if !self.cursor.is_blank() {
			return Err(place.unread());
		}
		self.cursor.skip_line();
		Ok(value)
	}

	fn held(&mut self, holder: Holder) -> Result<Value, String> {
		if self.cursor.is_blank() {
			self.cursor.skip_line();
			return self.block(holder);
		}
		self.cursor.skip_space();
		self.inline(holder)
	}

	fn inline(&mut self, holder: Holder) -> Result<Value, String> {
		let line = self.cursor.line();
		if line.starts_with('&') {
			return self.anchored(holder);
		}
		if line.starts_with('*') {
			return self.aliased();
		}
		if let Some(header) = BlockHeader::of(line) {
			return Ok(self.block_text(header, holder.indent));
		}
		if is_quoted(line) || line.starts_with(['[', '{']) {
			return self.flow();
		}
		if is_sign(line) || is_item(line) || key(line).is_some() {
			return Err(self.cursor.unread());
		}
		Ok(self.plain_text(holder.indent))
	}

	fn lose(&mut self, start: Cursor<'text>, cause: String, indent: usize, is_entry: bool) {
		self.cursor = start;
		self.cursor.skip_below(indent, is_entry);
		self.lost_list.push(LostText {
			cause,
			text: start.until(&self.cursor).to_owned(),
		});
	}

	fn mapping(&mut self, indent: usize) -> Result<Value, String> {
		let mut map = Map::new();
		loop {
			self.cursor.skip_blank();
			let line = self.cursor.line();
			let Some((name, size)) =
				key(line).filter(|_| self.cursor.column() == indent && !is_item(line))
			else {
				break;
			};
			let start = self.cursor;
			let kept = self
				.entry(&name, size, indent)
				.and_then(|value| put(&mut map, name, value).ok_or_else(|| start.unread()));
			match kept {
				Ok(()) => {}
				Err(cause) if indent == 0 => self.lose(start, cause, indent, true),
				Err(cause) => return Err(cause),
			}
		}
		Ok(Value::Object(map))
	}

	fn plain_text(&mut self, indent: usize) -> Value {
		let line = self.cursor.line();
		let mut text = plain(line).to_owned();
		let mut is_open = text.len() == line.len();
		self.cursor.skip_line();
		let mut is_folded = false;
		while is_open {
			let mut next = self.cursor;
			next.skip_blank();
			let skipped = self.cursor.until(&next);
			let next_line = next.line();
			let is_part = !next.is_end()
				&& next.column() > indent
				&& !skipped.contains('#')
				&& key(next_line).is_none();
			if !is_part {
				break;
			}
			let line_count = skipped.matches('\n').count();
			text.push_str(&if line_count == 0 {
				" ".to_owned()
			} else {
				"\n".repeat(line_count)
			});
			let part = plain(next_line);
			text.push_str(part);
			is_open = part.len() == next_line.len();
			is_folded = true;
			next.skip_line();
			self.cursor = next;
		}
		if is_folded {
			Value::from(text)
		} else {
			plain_value(&text)
		}
	}

	fn sequence(&mut self, indent: usize, needed: Option<&str>) -> Result<Value, String> {
		let mut list = Vec::new();
		loop {
			self.cursor.skip_blank();
			if self.cursor.is_end()
				|| self.cursor.column() != indent
				|| !is_item(self.cursor.line())
			{
				break;
			}
			let start = self.cursor;
			match (self.sequence_item(indent, needed), needed) {
				(Ok(value), _) => list.push(value),
				(Err(cause), Some(_)) => self.lose(start, cause, indent, false),
				(Err(cause), None) => return Err(cause),
			}
		}
		Ok(Value::Array(list))
	}

	fn sequence_item(&mut self, indent: usize, needed: Option<&str>) -> Result<Value, String> {
		let number = self.cursor.number();
		self.cursor.advance(1);
		let value = self.block(Holder::of_item(indent))?;
		self.verify_end(indent)?;
		match needed {
			Some(name) if value.get(name).is_none_or(Value::is_null) => {
				Err(format!("line {number} holds no `{name}`"))
			}
			_ => Ok(value),
		}
	}

	fn verify_end(&mut self, indent: usize) -> Result<(), String> {
		self.cursor.skip_blank();
		if self.cursor.is_end() || self.cursor.column() <= indent {
			return Ok(());
		}
		Err(self.cursor.unread())
	}
}

pub(super) fn read_yaml(text: &str) -> YamlReading {
	let mut reader = Reader {
		anchor_map: AnchorMap::new(),
		cursor: Cursor::new(text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text)),
		lost_list: Vec::new(),
	};
	reader.cursor.skip_blank();
	let start = reader.cursor;
	let line = start.line();
	let value = if key(line).is_some() {
		reader.mapping(start.column())
	} else if start.is_end() {
		Ok(Value::Null)
	} else {
		reader.flow()
	};
	reader.cursor.skip_blank();
	let is_whole = reader.cursor.is_end();
	let place = if value.is_err() { start } else { reader.cursor };
	if value.is_err() || !is_whole {
		reader.lost_list.push(LostText {
			cause: value
				.as_ref()
				.err()
				.cloned()
				.unwrap_or_else(|| place.unread()),
			text: place.rest().to_owned(),
		});
	}
	YamlReading {
		lost_list: reader.lost_list,
		value: value.unwrap_or_default(),
	}
}
