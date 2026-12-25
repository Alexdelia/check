use std::collections::{BTreeMap, BTreeSet};

use crate::SettingError;
use crate::check_table::CheckTable;
use crate::closest::suggestion;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Node<'text> {
	pub after_list: &'text [String],
	pub table: &'text CheckTable<'text>,
}

#[derive(Debug)]
pub(crate) struct Graph<'text> {
	disabled_list: &'text [&'text str],
	node_map: BTreeMap<&'text str, Node<'text>>,
}

impl<'text> Graph<'text> {
	fn cycle(&self) -> Vec<&'text str> {
		let settled = self.settled();
		self.node_map
			.keys()
			.find(|&name| !settled.contains(name))
			.map_or_else(Vec::new, |start| self.walk(start, &settled))
	}

	pub(crate) fn new(
		node_list: impl Iterator<Item = Node<'text>>,
		disabled_list: &'text [&'text str],
	) -> Self {
		Self {
			disabled_list,
			node_map: node_list.map(|node| (node.table.name, node)).collect(),
		}
	}

	fn settled(&self) -> BTreeSet<&'text str> {
		let mut settled = BTreeSet::new();
		loop {
			let free_list: Vec<&str> = self
				.node_map
				.iter()
				.filter(|&(name, node)| {
					!settled.contains(name)
						&& node
							.after_list
							.iter()
							.all(|after| settled.contains(after.as_str()))
				})
				.map(|(&name, _)| name)
				.collect();
			if free_list.is_empty() {
				return settled;
			}
			settled.extend(free_list);
		}
	}

	fn unknown_name(&self, node: &Node<'_>, name: &str) -> SettingError {
		let own = node.table.name;
		let place = node.table.place_of("after");
		if self.disabled_list.contains(&name) {
			return place
				.error(format!(
					"check '{own}' runs after '{name}', which is disabled"
				))
				.with_help(format!("take '{name}' out of 'after' or enable it"));
		}
		let error = place.error(format!(
			"check '{own}' runs after '{name}', which does not exist"
		));
		let name_list: Vec<&str> = self
			.node_map
			.keys()
			.copied()
			.filter(|&known| known != own)
			.collect();
		match suggestion(name, &name_list) {
			Some(help) => error.with_help(help),
			None => error,
		}
	}

	pub(crate) fn verify(&self) -> Result<(), SettingError> {
		for node in self.node_map.values() {
			if let Some(name) = node
				.after_list
				.iter()
				.find(|name| !self.node_map.contains_key(name.as_str()))
			{
				return Err(self.unknown_name(node, name));
			}
		}
		let path = self.cycle();
		path.first()
			.and_then(|name| self.node_map.get(name))
			.map_or(Ok(()), |node| {
				Err(node
					.table
					.place_of("after")
					.error(format!(
						"cycle in 'after': {path}",
						path = path.join(" -> ")
					))
					.with_help("each check runs after the next one, break the chain at 1 place"))
			})
	}

	fn walk(&self, start: &'text str, settled: &BTreeSet<&str>) -> Vec<&'text str> {
		let mut path = vec![start];
		let mut current = start;
		while let Some(next) = self.node_map.get(current).and_then(|node| {
			node.after_list
				.iter()
				.map(String::as_str)
				.find(|&after| !settled.contains(after))
		}) {
			let seen = path.iter().position(|&name| name == next);
			path.push(next);
			if let Some(index) = seen {
				return path.split_off(index);
			}
			current = next;
		}
		path
	}
}
