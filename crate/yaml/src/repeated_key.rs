use std::borrow::Cow;
use std::collections::HashMap;

use granit_parser::Marker;

use crate::node::Node;
use crate::scalar::Scalar;
use crate::step::{Step, step_stream};
use crate::yaml_error::{YamlError, number};

const SHOWN_SIZE: usize = 60;

#[derive(Debug, Default)]
struct Finder<'text> {
	found_list: Vec<YamlError>,
	open_list: Vec<Option<KnownKey<'text>>>,
}

#[derive(Debug, Eq, Hash, PartialEq)]
struct Key<'text> {
	is_text: bool,
	name: Cow<'text, str>,
}

#[derive(Debug, Default)]
struct KnownKey<'text> {
	is_value_next: bool,
	line_map: HashMap<Key<'text>, u32>,
}

impl<'text> Finder<'text> {
	fn compare(&mut self, scalar: Scalar<'text>, place: &Marker) {
		let shown = shown_name(&scalar.text);
		let key = Key {
			is_text: matches!(scalar.node, Node::Text(_)),
			name: scalar.text,
		};
		let earlier = self
			.open_list
			.last_mut()
			.and_then(Option::as_mut)
			.and_then(|known| known.line_map.insert(key, number(place.line())));
		if let Some(line) = earlier {
			self.found_list.push(YamlError::at(
				place,
				format!("the key `{shown}` stands in line {line} already"),
			));
		}
	}

	fn starts_key(&mut self) -> bool {
		let Some(Some(known)) = self.open_list.last_mut() else {
			return false;
		};
		known.is_value_next = !known.is_value_next;
		known.is_value_next
	}

	fn take(&mut self, step: Step<'text>, place: &Marker) {
		match step {
			Step::Alias(_) => {
				let _: bool = self.starts_key();
			}
			Step::End => drop(self.open_list.pop()),
			Step::List(_) => {
				let _: bool = self.starts_key();
				self.open_list.push(None);
			}
			Step::Map(_) => {
				let _: bool = self.starts_key();
				self.open_list.push(Some(KnownKey::default()));
			}
			Step::Scalar(_, scalar) => {
				if self.starts_key() && !scalar.is_merge {
					self.compare(scalar, place);
				}
			}
		}
	}
}

#[must_use]
pub fn repeated_key_list(text: &str) -> Vec<YamlError> {
	let mut finder = Finder::default();
	for (step, place) in step_stream(text).map_while(Result::ok) {
		finder.take(step, &place);
	}
	finder.found_list
}

fn shown_name(name: &str) -> String {
	let start: String = name.chars().take(SHOWN_SIZE).collect();
	let end = if start.len() < name.len() { ".." } else { "" };
	format!("{shown}{end}", shown = start.escape_debug())
}
