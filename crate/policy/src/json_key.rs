use std::borrow::Cow;
use std::collections::HashMap;

const DEPTH_LIMIT: usize = 10_000;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum JsonFault {
	Deep {
		offset: usize,
	},
	Twice {
		line: u32,
		name: String,
		offset: usize,
	},
}

#[derive(Debug)]
struct Finder<'text> {
	fault_list: Vec<JsonFault>,
	line: u32,
	open_list: Vec<Option<KnownKey<'text>>>,
	text: &'text str,
}

#[derive(Debug, Default)]
struct KnownKey<'text> {
	is_value_next: bool,
	line_map: HashMap<Cow<'text, str>, u32>,
}

impl Finder<'_> {
	fn close(&mut self) {
		drop(self.open_list.pop());
	}

	fn name(&mut self, start: usize, end: usize) {
		let Some(Some(known)) = self.open_list.last_mut() else {
			return;
		};
		if known.is_value_next {
			return;
		}
		let text = self
			.text
			.get(start.saturating_add(1)..end.saturating_sub(1))
			.unwrap_or_default();
		let name = key_name(text, self.text.get(start..end).unwrap_or_default());
		let shown = name.to_string();
		if let Some(line) = known.line_map.insert(name, self.line) {
			self.fault_list.push(JsonFault::Twice {
				line,
				name: shown,
				offset: start,
			});
		}
	}

	fn sign(&mut self, byte: u8) {
		match byte {
			b'[' => self.open_list.push(None),
			b'{' => self.open_list.push(Some(KnownKey::default())),
			b']' | b'}' => self.close(),
			b',' | b':' => {
				if let Some(Some(known)) = self.open_list.last_mut() {
					known.is_value_next = byte == b':';
				}
			}
			b'\n' => self.line = self.line.saturating_add(1),
			_ => {}
		}
	}
}

pub(crate) fn fault_list(text: &str) -> Vec<JsonFault> {
	let mut finder = Finder {
		fault_list: Vec::new(),
		line: 1,
		open_list: Vec::new(),
		text,
	};
	let mut offset = 0_usize;
	while let Some(byte) = text.as_bytes().get(offset).copied() {
		if byte == b'"' {
			let end = text_end(text.as_bytes(), offset);
			finder.name(offset, end);
			offset = end;
			continue;
		}
		finder.sign(byte);
		if finder.open_list.len() > DEPTH_LIMIT {
			finder.fault_list.push(JsonFault::Deep { offset });
			break;
		}
		offset = offset.saturating_add(1);
	}
	finder.fault_list
}

fn key_name<'text>(text: &'text str, quoted: &str) -> Cow<'text, str> {
	if !text.contains('\\') {
		return Cow::Borrowed(text);
	}
	Cow::Owned(serde_json::from_str(quoted).unwrap_or_else(|_| text.to_owned()))
}

fn text_end(content: &[u8], start: usize) -> usize {
	let mut offset = start.saturating_add(1);
	while let Some(byte) = content.get(offset) {
		offset = offset.saturating_add(1);
		match byte {
			b'"' => return offset,
			b'\\' => offset = offset.saturating_add(1),
			_ => {}
		}
	}
	content.len()
}
