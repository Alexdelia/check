use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::named_path::named_path_list;

const JUDGED_AGAIN: &str = ": judged again";
const SEPARATOR: &str = ", ";

#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct Witness {
	is_judged_again: bool,
	name_set: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UnownedChange {
	settled_set: BTreeSet<PathBuf>,
	witness_map: BTreeMap<PathBuf, Witness>,
}

impl UnownedChange {
	pub(crate) fn add(&mut self, path_set: &BTreeSet<PathBuf>, name: &str, is_judged_again: bool) {
		for path in path_set {
			let witness = self.witness_map.entry(path.clone()).or_default();
			witness.is_judged_again |= is_judged_again;
			let _: bool = witness.name_set.insert(name.to_owned());
		}
	}

	pub(crate) fn message_list(&self) -> Vec<String> {
		let mut group_map: BTreeMap<&Witness, Vec<&PathBuf>> = BTreeMap::new();
		for (path, witness) in &self.witness_map {
			if !self.settled_set.contains(path) {
				group_map.entry(witness).or_default().push(path);
			}
		}
		group_map
			.into_iter()
			.map(|(witness, path_list)| {
				let name_list: Vec<&str> = witness.name_set.iter().map(String::as_str).collect();
				format!(
					"{paths} changed while {names} ran{end}",
					end = if witness.is_judged_again {
						JUDGED_AGAIN
					} else {
						""
					},
					names = name_list.join(SEPARATOR),
					paths = named_path_list(path_list, SEPARATOR)
				)
			})
			.collect()
	}

	pub(crate) fn settle(&mut self, path_set: &BTreeSet<PathBuf>) {
		self.settled_set.extend(path_set.iter().cloned());
	}
}
