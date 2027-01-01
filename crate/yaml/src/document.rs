use std::collections::BTreeMap;

use granit_parser::Marker;
use serde_json::Value;

use crate::node::{Node, Yaml};
use crate::open_map::{Key, OpenMap};
use crate::scalar::Scalar;
use crate::step::{Step, step_stream};
use crate::yaml_error::{YamlError, number};

const COPY_LIMIT: usize = 1_000_000;
const DEPTH_LIMIT: usize = 512;

#[derive(Debug)]
enum Content {
	List(Vec<Yaml>),
	Map(OpenMap),
}

#[derive(Clone, Debug)]
struct Held {
	depth: usize,
	key: Option<Key>,
	size: usize,
	value: Yaml,
}

#[derive(Debug, Default)]
struct Loader {
	anchor_map: BTreeMap<usize, Held>,
	copy_count: usize,
	document_list: Vec<Yaml>,
	open_list: Vec<Open>,
}

#[derive(Debug)]
struct Open {
	anchor: usize,
	content: Content,
	depth: usize,
	line: u32,
	size: usize,
}

impl Held {
	fn into_key(self) -> Key {
		self.key
			.unwrap_or_else(|| Key::Name(Value::from(&self.value).to_string()))
	}

	fn scalar(scalar: Scalar<'_>, place: &Marker) -> Self {
		Self {
			depth: 1,
			key: Some(if scalar.is_merge {
				Key::Merge(*place)
			} else {
				Key::Name(scalar.text.into_owned())
			}),
			size: 1,
			value: Yaml {
				line: number(place.line()),
				node: scalar.node,
			},
		}
	}
}

impl Loader {
	fn close(&mut self) -> Result<(), YamlError> {
		if let Some(open) = self.open_list.pop() {
			let anchor = open.anchor;
			let held = open.closed()?;
			self.put(anchor, held);
		}
		Ok(())
	}

	fn copied(&mut self, anchor: usize, place: &Marker) -> Result<Held, YamlError> {
		let held =
			self.anchor_map.get(&anchor).cloned().ok_or_else(|| {
				YamlError::at(place, "a name cannot stand inside of what it marks")
			})?;
		self.copy_count = self.copy_count.saturating_add(held.size);
		if self.copy_count > COPY_LIMIT {
			return Err(YamlError::at(
				place,
				"names repeat more than 1 million values",
			));
		}
		if held.depth.saturating_add(self.open_list.len()) > DEPTH_LIMIT {
			return Err(YamlError::at(place, "names nest more than 512 levels"));
		}
		Ok(held)
	}

	fn open(&mut self, anchor: usize, content: Content, place: &Marker) {
		self.open_list.push(Open {
			anchor,
			content,
			depth: 0,
			line: number(place.line()),
			size: 0,
		});
	}

	fn put(&mut self, anchor: usize, held: Held) {
		if anchor > 0 {
			drop(self.anchor_map.insert(anchor, held.clone()));
		}
		if let Some(open) = self.open_list.last_mut() {
			open.take(held);
		} else {
			self.document_list.push(held.value);
		}
	}

	fn take(&mut self, step: Step<'_>, place: &Marker) -> Result<(), YamlError> {
		match step {
			Step::Alias(anchor) => {
				let held = self.copied(anchor, place)?;
				self.put(0, held);
			}
			Step::End => self.close()?,
			Step::List(anchor) => self.open(anchor, Content::List(Vec::new()), place),
			Step::Map(anchor) => self.open(anchor, Content::Map(OpenMap::default()), place),
			Step::Scalar(anchor, scalar) => self.put(anchor, Held::scalar(scalar, place)),
		}
		Ok(())
	}
}

impl Open {
	fn closed(self) -> Result<Held, YamlError> {
		Ok(Held {
			depth: self.depth.saturating_add(1),
			key: None,
			size: self.size.saturating_add(1),
			value: Yaml {
				line: self.line,
				node: match self.content {
					Content::List(list) => Node::List(list),
					Content::Map(map) => Node::Map(map.closed()?),
				},
			},
		})
	}

	fn take(&mut self, held: Held) {
		self.depth = self.depth.max(held.depth);
		self.size = self.size.saturating_add(held.size);
		match &mut self.content {
			Content::List(list) => list.push(held.value),
			Content::Map(map) if map.awaits_key() => map.put_key(held.into_key()),
			Content::Map(map) => map.put_value(held.value),
		}
	}
}

pub fn document_list(text: &str) -> Result<Vec<Yaml>, YamlError> {
	let mut loader = Loader::default();
	for result in step_stream(text) {
		let (step, place) = result?;
		loader.take(step, &place)?;
	}
	Ok(loader.document_list)
}
