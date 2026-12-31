use std::collections::BTreeSet;

use crate::yaml_line::{YamlLine, line_list};

const DEPENDENCY: &str = "dependencies";
const DEVELOPMENT: &str = "dev_dependencies";
const FLUTTER: &str = "flutter";
const KIT: &str = "sdk";
const NAME: &str = "name";
const RESOLUTION: &str = "resolution";
const WORKSPACE: &str = "workspace";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Pubspec {
	pub dependency_set: BTreeSet<String>,
	pub development_set: BTreeSet<String>,
	pub is_flutter: bool,
	pub is_member: bool,
	pub is_workspace: bool,
	pub name: String,
}

impl Pubspec {
	fn add(&mut self, table: &str, path: &[String], value: &str) {
		let set = match table {
			DEPENDENCY => &mut self.dependency_set,
			DEVELOPMENT => &mut self.development_set,
			_ => return,
		};
		if let Some(name) = path.first() {
			let _: bool = set.insert(name.clone());
		}
		if path.get(1).is_some_and(|key| key == KIT) && value == FLUTTER {
			self.is_flutter = true;
		}
	}

	fn add_top(&mut self, key: &str, value: &str) {
		match key {
			NAME => value.clone_into(&mut self.name),
			RESOLUTION => self.is_member = value == WORKSPACE,
			WORKSPACE => self.is_workspace = true,
			_ => {}
		}
	}
}

#[must_use]
pub fn pubspec(text: &str) -> Option<Pubspec> {
	let mut found = Pubspec::default();
	let mut open_list: Vec<(usize, String)> = Vec::new();
	for YamlLine { indent, pair_list } in line_list(text) {
		while open_list.last().is_some_and(|(outer, _)| *outer >= indent) {
			drop(open_list.pop());
		}
		let above: Vec<String> = open_list.iter().map(|(_, key)| key.clone()).collect();
		for (inner, value) in &pair_list {
			let mut path = above.clone();
			path.extend(inner.iter().cloned());
			match path.split_first() {
				Some((table, [])) => found.add_top(table, value),
				Some((table, rest)) => found.add(table, rest, value),
				None => {}
			}
		}
		if let Some((first, _)) = pair_list.into_iter().next()
			&& let Some(key) = first.into_iter().next()
		{
			open_list.push((indent, key));
		}
	}
	(!found.name.is_empty()).then_some(found)
}
