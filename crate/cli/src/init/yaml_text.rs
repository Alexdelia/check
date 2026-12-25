use serde_json::{Map, Value};

use super::yaml_block::{BlockHeader, indent_of};
use super::yaml_scalar::{key_and_rest, scalar, without_comment};

const DOCUMENT_START: &str = "---";
const ITEM: char = '-';

#[derive(Clone, Debug)]
struct Line {
	indent: usize,
	number: usize,
	text: String,
}

#[derive(Debug)]
struct Reader {
	line_list: Vec<Line>,
	position: usize,
}

impl Reader {
	const fn advance(&mut self) {
		self.position = self.position.saturating_add(1);
	}

	fn block(&mut self, least: usize) -> Result<Value, String> {
		let Some(line) = self.peek().filter(|line| line.indent >= least).cloned() else {
			return Ok(Value::Null);
		};
		if is_item(&line.text) {
			self.sequence(line.indent)
		} else if key_and_rest(&line.text).is_some() {
			self.mapping(line.indent)
		} else {
			self.advance();
			scalar(&line.text).ok_or_else(|| unread(&line))
		}
	}

	fn entry_value(&mut self, line: &Line, rest: &str) -> Result<Value, String> {
		self.advance();
		if !rest.is_empty() {
			return scalar(rest).ok_or_else(|| unread(line));
		}
		let holds_item = self
			.peek()
			.is_some_and(|next| next.indent == line.indent && is_item(&next.text));
		if holds_item {
			self.sequence(line.indent)
		} else {
			self.block(line.indent.saturating_add(1))
		}
	}

	fn mapping(&mut self, indent: usize) -> Result<Value, String> {
		let mut map = Map::new();
		while let Some(line) = self.peek().filter(|line| line.indent == indent).cloned() {
			let Some((key, rest)) = key_and_rest(&line.text).filter(|_| !is_item(&line.text))
			else {
				break;
			};
			let value = self.entry_value(&line, rest)?;
			drop(map.insert(key, value));
		}
		Ok(Value::Object(map))
	}

	fn peek(&self) -> Option<&Line> {
		self.line_list.get(self.position)
	}

	fn sequence(&mut self, indent: usize) -> Result<Value, String> {
		let mut list = Vec::new();
		while let Some(line) = self
			.line_list
			.get_mut(self.position)
			.filter(|line| line.indent == indent && is_item(&line.text))
		{
			let rest = line.text.trim_start_matches(ITEM).trim_start().to_owned();
			let inner = indent
				.saturating_add(line.text.chars().count())
				.saturating_sub(rest.chars().count());
			if rest.is_empty() {
				self.advance();
			} else {
				line.indent = inner;
				line.text = rest;
			}
			list.push(self.block(indent.saturating_add(1))?);
		}
		Ok(Value::Array(list))
	}
}

pub(crate) fn yaml_value(text: &str) -> Result<Value, String> {
	let line_list = line_list(text);
	if let Ok(value) = serde_json::from_str(&joined(&line_list)) {
		return Ok(value);
	}
	let mut reader = Reader {
		line_list,
		position: 0,
	};
	let value = reader.block(0)?;
	reader.peek().map_or(Ok(value), |line| Err(unread(line)))
}

fn is_item(text: &str) -> bool {
	text == "-" || text.starts_with("- ")
}

fn joined(line_list: &[Line]) -> String {
	line_list
		.iter()
		.map(|line| line.text.as_str())
		.collect::<Vec<_>>()
		.join("\n")
}

fn line_list(whole: &str) -> Vec<Line> {
	let mut line_list = Vec::new();
	let mut rest = (1..).zip(whole.lines()).peekable();
	while let Some((number, raw)) = rest.next() {
		let line = without_comment(raw);
		if raw.starts_with(DOCUMENT_START) || line.trim().is_empty() {
			continue;
		}
		let indent = indent_of(line);
		let text = BlockHeader::of(line.trim(), indent).map_or_else(
			|| line.trim().to_owned(),
			|header| {
				let mut body = Vec::new();
				while let Some((_, held)) = rest.next_if(|(_, next)| header.holds(next)) {
					body.push(held);
				}
				format!(
					"{start} {value}",
					start = header.start,
					value = Value::from(header.text(&body))
				)
			},
		);
		line_list.push(Line {
			indent,
			number,
			text,
		});
	}
	line_list
}

fn unread(line: &Line) -> String {
	format!(
		"line {number} is not understood: {text}",
		number = line.number,
		text = line.text
	)
}
