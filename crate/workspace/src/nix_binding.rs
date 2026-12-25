use std::collections::{BTreeMap, BTreeSet};

use crate::nix_expression::expression_length;
use crate::nix_literal::word_length;

const INHERIT: &[u8] = b"inherit";
const INPUT_PREFIX: &[u8] = b"inputs.";
const INPUT_SUFFIX_LIST: [&[u8]; 3] = [b".flake", b".follows", b".url"];

#[derive(Debug, Default)]
pub(crate) struct NixBinding {
	pub input_set: BTreeSet<Vec<u8>>,
	pub parameter_set: BTreeSet<Vec<u8>>,
	pub value_map: BTreeMap<Vec<u8>, Vec<Vec<u8>>>,
}

impl NixBinding {
	fn add(&mut self, name: &[u8], value: &[u8]) {
		self.value_map
			.entry(name.to_vec())
			.or_default()
			.push(value.to_vec());
	}

	fn add_inherited(&mut self, after: &[u8]) {
		let Some(inside) = after.trim_ascii_start().strip_prefix(b"(") else {
			return;
		};
		let length = expression_length(inside, b")");
		let (source, rest) = inside.split_at_checked(length).unwrap_or((inside, &[]));
		let names = rest.get(1..).unwrap_or_default();
		let end = expression_length(names, b";");
		for name in names
			.get(..end)
			.unwrap_or_default()
			.split(u8::is_ascii_whitespace)
			.filter(|name| !name.is_empty())
		{
			self.add(name, &[source.trim_ascii(), b".", name].concat());
		}
	}

	fn add_input(&mut self, word: &[u8]) {
		let name = word
			.strip_prefix(INPUT_PREFIX)
			.or_else(|| {
				INPUT_SUFFIX_LIST
					.iter()
					.find_map(|suffix| word.strip_suffix(*suffix))
			})
			.and_then(|rest| rest.split(|byte| *byte == b'.').next())
			.filter(|name| *name != b"self");
		self.input_set.extend(name.map(<[u8]>::to_vec));
	}

	fn add_word(&mut self, word: &[u8], after: &[u8]) {
		self.add_input(word);
		if word == INHERIT {
			self.add_inherited(after);
			return;
		}
		match after.trim_ascii_start() {
			[b'=', next, rest @ ..] if *next != b'=' => {
				let value = [&[*next], rest].concat();
				let end = expression_length(&value, b";");
				self.add(word, value.get(..end).unwrap_or_default());
			}
			[b'?', rest @ ..] => {
				let end = expression_length(rest, b",");
				self.add(word, rest.get(..end).unwrap_or_default());
			}
			[b':', next, ..] if next.is_ascii_whitespace() => {
				let _: bool = self.parameter_set.insert(word.to_vec());
			}
			_ => {}
		}
	}

	pub(crate) fn extend(&mut self, other: Self) {
		self.input_set.extend(other.input_set);
		self.parameter_set.extend(other.parameter_set);
		for (name, value_list) in other.value_map {
			self.value_map.entry(name).or_default().extend(value_list);
		}
	}

	pub(crate) fn of(text: &[u8]) -> Self {
		let mut found = Self::default();
		let mut rest = text;
		while !rest.is_empty() {
			let length = word_length(rest);
			let (word, after) = rest.split_at_checked(length.max(1)).unwrap_or_default();
			if length > 0 {
				found.add_word(word, after);
			}
			rest = after;
		}
		found
	}
}
