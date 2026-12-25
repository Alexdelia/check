use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(from = "Option<Resolve>")]
pub(crate) struct DependencyGraph(BTreeMap<String, Vec<String>>);

#[derive(Debug, Deserialize)]
struct Resolve {
	nodes: Vec<Node>,
}

#[derive(Debug, Deserialize)]
struct Node {
	dependencies: Vec<String>,
	id: String,
}

impl DependencyGraph {
	pub(crate) fn nearest_list(&self, start: &str, is_wanted: impl Fn(&str) -> bool) -> Vec<&str> {
		let mut seen_set = BTreeSet::new();
		let mut found_list = Vec::new();
		let mut waiting_list = self.next_list(start);
		while let Some(id) = waiting_list.pop() {
			if !seen_set.insert(id) {
				continue;
			}
			if is_wanted(id) {
				found_list.push(id);
			} else {
				waiting_list.extend(self.next_list(id));
			}
		}
		found_list
	}

	fn next_list(&self, id: &str) -> Vec<&str> {
		self.0
			.get(id)
			.into_iter()
			.flatten()
			.map(String::as_str)
			.collect()
	}
}

impl From<Option<Resolve>> for DependencyGraph {
	fn from(resolve: Option<Resolve>) -> Self {
		Self(
			resolve
				.into_iter()
				.flat_map(|found| found.nodes)
				.map(|node| (node.id, node.dependencies))
				.collect(),
		)
	}
}
