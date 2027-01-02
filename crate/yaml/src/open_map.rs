use std::collections::HashMap;
use std::mem::take;

use granit_parser::Marker;

use crate::node::{Node, Yaml};
use crate::yaml_error::YamlError;

pub(crate) const NO_MAP: &str = "`<<` takes a map or a list of maps";

#[derive(Clone, Debug)]
pub(crate) enum Key {
	Merge(Marker),
	Name(String),
}

#[derive(Debug, Default)]
pub(crate) struct OpenMap {
	key: Option<Key>,
	merge_list: Vec<(Marker, Yaml)>,
	pair_list: Vec<(String, Yaml)>,
	place_map: HashMap<String, usize>,
}

impl OpenMap {
	pub(crate) const fn awaits_key(&self) -> bool {
		self.key.is_none()
	}

	pub(crate) fn closed(mut self) -> Result<Vec<(String, Yaml)>, YamlError> {
		for (place, value) in take(&mut self.merge_list).into_iter().rev() {
			for pair_list in merged_list(value).ok_or_else(|| YamlError::at(&place, NO_MAP))? {
				self.fill(pair_list);
			}
		}
		Ok(self.pair_list)
	}

	fn fill(&mut self, pair_list: Vec<(String, Yaml)>) {
		for (name, value) in pair_list {
			if !self.place_map.contains_key(&name) {
				self.set(name, value);
			}
		}
	}

	pub(crate) fn put_key(&mut self, key: Key) {
		self.key = Some(key);
	}

	pub(crate) fn put_value(&mut self, value: Yaml) {
		match self.key.take() {
			Some(Key::Merge(place)) => self.merge_list.push((place, value)),
			Some(Key::Name(name)) => self.set(name, value),
			None => {}
		}
	}

	fn set(&mut self, name: String, value: Yaml) {
		let known = self
			.place_map
			.get(&name)
			.and_then(|&place| self.pair_list.get_mut(place));
		if let Some((_, earlier)) = known {
			*earlier = value;
			return;
		}
		let _: Option<usize> = self.place_map.insert(name.clone(), self.pair_list.len());
		self.pair_list.push((name, value));
	}
}

fn map_of(value: Yaml) -> Option<Vec<(String, Yaml)>> {
	if let Node::Map(pair_list) = value.node {
		return Some(pair_list);
	}
	None
}

fn merged_list(value: Yaml) -> Option<Vec<Vec<(String, Yaml)>>> {
	if let Node::List(list) = value.node {
		return list.into_iter().map(map_of).collect();
	}
	map_of(value).map(|pair_list| vec![pair_list])
}
