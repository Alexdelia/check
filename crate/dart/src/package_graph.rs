use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct GraphFile {
	packages: Vec<GraphPackage>,
}

#[derive(Debug, Deserialize)]
struct GraphPackage {
	#[serde(default)]
	dependencies: Vec<String>,
	name: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PackageGraph {
	dependency_map: BTreeMap<String, Vec<String>>,
}

impl PackageGraph {
	pub(crate) fn parse(text: &str) -> Option<Self> {
		let file: GraphFile = serde_json::from_str(text).ok()?;
		Some(Self {
			dependency_map: file
				.packages
				.into_iter()
				.map(|package| (package.name, package.dependencies))
				.collect(),
		})
	}

	pub(crate) fn reached_set(&self, start: &str) -> Option<BTreeSet<&str>> {
		let mut reached_set = BTreeSet::new();
		let mut waiting_list = vec![start];
		while let Some(name) = waiting_list.pop() {
			for dependency in self.dependency_map.get(name)? {
				if reached_set.insert(dependency.as_str()) {
					waiting_list.push(dependency);
				}
			}
		}
		Some(reached_set)
	}
}
