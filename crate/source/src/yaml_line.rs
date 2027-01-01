use std::mem;

const COMMENT: char = '#';
const DEEPEST_KEY: usize = 3;
const FLOW_CLOSE: [char; 2] = ['}', ']'];
const FLOW_OPEN: [char; 2] = ['{', '['];
const QUOTE_LIST: [char; 2] = ['"', '\''];

pub(crate) type Pair = (Vec<String>, String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct YamlLine {
	pub indent: usize,
	pub pair_list: Vec<Pair>,
}

#[derive(Debug, Default)]
struct Flow {
	key_list: Vec<String>,
	pair_list: Vec<Pair>,
	text: String,
	value: Option<String>,
}

impl Flow {
	fn add(&mut self, key: String, value: String) {
		if self.key_list.len() < DEEPEST_KEY {
			let path = self.key_list.iter().cloned().chain([key]).collect();
			self.pair_list.push((path, value));
		}
	}

	fn close(&mut self) {
		self.end_pair();
		drop(self.key_list.pop());
	}

	fn end_pair(&mut self) {
		let text = unquoted(&mem::take(&mut self.text));
		if let Some(key) = self.value.take() {
			self.add(key, text);
			return;
		}
		if !text.is_empty() {
			self.add(text, String::new());
		}
	}

	fn open(&mut self) {
		let key = self.value.take().unwrap_or_default();
		if !key.is_empty() {
			self.add(key.clone(), String::new());
		}
		self.key_list.push(key);
		self.text.clear();
	}
}

pub(crate) fn line_list(text: &str) -> Vec<YamlLine> {
	let mut found_list = Vec::new();
	let mut line_iterator = text.trim_start_matches('\u{feff}').lines();
	while let Some(line) = line_iterator.next() {
		let whole = without_comment(line);
		let content = whole.trim();
		if content.is_empty() || content.starts_with('-') {
			continue;
		}
		let indent = whole.len().saturating_sub(whole.trim_start().len());
		let Some((key, value)) = split_pair(content) else {
			continue;
		};
		if !value.starts_with(FLOW_OPEN) {
			found_list.push(YamlLine {
				indent,
				pair_list: vec![(vec![key], unquoted(value))],
			});
			continue;
		}
		let mut flow = value.to_owned();
		let mut depth = depth_of(value);
		while depth > 0 {
			let Some(next) = line_iterator.next() else {
				break;
			};
			let more = without_comment(next);
			depth = depth.saturating_add(depth_of(more));
			flow.push(' ');
			flow.push_str(more);
		}
		found_list.push(YamlLine {
			indent,
			pair_list: flow_pair_list(key, &flow),
		});
	}
	found_list
}

fn depth_of(text: &str) -> isize {
	unquoted_letter_list(text)
		.map(|(_, letter)| {
			if FLOW_OPEN.contains(&letter) {
				1
			} else if FLOW_CLOSE.contains(&letter) {
				-1
			} else {
				0
			}
		})
		.sum()
}

fn flow_pair_list(key: String, text: &str) -> Vec<Pair> {
	let mut flow = Flow {
		value: Some(key),
		..Flow::default()
	};
	let mut sign_map = unquoted_letter_list(text).peekable();
	for (at, letter) in text.char_indices() {
		let is_sign = sign_map.next_if(|(place, _)| *place == at).is_some();
		match letter {
			'{' | '[' if is_sign => flow.open(),
			'}' | ']' if is_sign => flow.close(),
			',' if is_sign => flow.end_pair(),
			':' if is_sign && flow.value.is_none() => {
				flow.value = Some(unquoted(&mem::take(&mut flow.text)));
			}
			_ => flow.text.push(letter),
		}
	}
	flow.pair_list
}

fn split_pair(content: &str) -> Option<(String, &str)> {
	let (at, _) = unquoted_letter_list(content).find(|&(at, letter)| {
		letter == ':'
			&& content
				.get(at.saturating_add(1)..)
				.is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
	})?;
	let (key, rest) = content.split_at_checked(at)?;
	Some((unquoted(key), rest.get(1..)?.trim()))
}

fn unquoted(text: &str) -> String {
	let inside = text.trim();
	QUOTE_LIST
		.iter()
		.find_map(|&quote| inside.strip_prefix(quote)?.strip_suffix(quote))
		.unwrap_or(inside)
		.to_owned()
}

fn unquoted_letter_list(text: &str) -> impl Iterator<Item = (usize, char)> {
	let mut quote = None;
	let mut before = ' ';
	text.char_indices().filter(move |&(_, letter)| {
		let starts = !before.is_alphanumeric();
		before = letter;
		match quote {
			Some(open) if open == letter => {
				quote = None;
				false
			}
			Some(_) => false,
			None if starts && QUOTE_LIST.contains(&letter) => {
				quote = Some(letter);
				false
			}
			None => true,
		}
	})
}

fn without_comment(line: &str) -> &str {
	let end = unquoted_letter_list(line)
		.find(|&(at, letter)| {
			letter == COMMENT
				&& line
					.get(..at)
					.is_some_and(|before| before.is_empty() || before.ends_with([' ', '\t']))
		})
		.map_or(line.len(), |(at, _)| at);
	line.get(..end).unwrap_or(line).trim_end()
}
