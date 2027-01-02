use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RunRecord {
	pub input_map: BTreeMap<String, String>,
	pub part_map: BTreeMap<String, String>,
	pub passed: bool,
}

impl RunRecord {
	#[must_use]
	pub fn changed_input(&self, earlier: &Self) -> Vec<String> {
		changed(&self.input_map, &earlier.input_map)
	}

	#[must_use]
	pub fn changed_part(&self, earlier: &Self) -> Vec<String> {
		changed(&self.part_map, &earlier.part_map)
	}

	#[must_use]
	pub fn new_input(&self, earlier: &Self) -> Vec<String> {
		self.input_map
			.keys()
			.filter(|name| !earlier.input_map.contains_key(*name))
			.cloned()
			.collect()
	}
}

fn changed(now: &BTreeMap<String, String>, before: &BTreeMap<String, String>) -> Vec<String> {
	let present = now
		.iter()
		.filter(|&(name, content)| before.get(name) != Some(content));
	let removed = before.iter().filter(|&(name, _)| !now.contains_key(name));
	let mut name_list: Vec<String> = present
		.chain(removed)
		.map(|(name, _)| name.clone())
		.collect();
	name_list.sort_unstable();
	name_list
}
