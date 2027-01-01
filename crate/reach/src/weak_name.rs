use std::collections::{BTreeMap, BTreeSet};

use object::{Digest, Encoder, Target};

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::group::Group;
use crate::number::small;

pub(crate) type WeakPlace = (u32, u32);

pub(crate) fn weak_group_list(graph: &AtomGraph<'_>) -> Result<Vec<(WeakPlace, Group)>, Undecided> {
	let mut weak_map = BTreeMap::new();
	for (at, table) in (0..).zip(graph.table_list()) {
		for atom in 0..small(table.atom_list.len())? {
			for target in table.target_list(atom) {
				if let Target::WeakName(name) = *target {
					let _: Option<Digest> =
						weak_map.insert((at, name), table.name(name).unwrap_or_default());
				}
			}
		}
	}
	let wanted_set = wanted_set(graph, &weak_map.values().copied().collect());
	Ok(weak_map
		.into_iter()
		.map(|((at, name), id)| {
			let node = usize::try_from(at)
				.ok()
				.and_then(|table| graph.meaning(table, name));
			let mut encoder = Encoder::default();
			encoder.restart("weak");
			encoder.push_byte_list(&node.map_or_else(Vec::new, |known| graph.way_list(known)));
			if node.is_none() {
				encoder.push_digest(id);
				encoder.push_tag(u8::from(wanted_set.contains(&id)));
			}
			let group = Group {
				is_choice: false,
				is_weak_list: Vec::new(),
				node_list: node.into_iter().collect(),
				own: encoder.digest(),
				shape_list: Vec::new(),
			};
			((at, name), group)
		})
		.collect())
}

fn wanted_set(graph: &AtomGraph<'_>, weak_set: &BTreeSet<Digest>) -> BTreeSet<Digest> {
	if weak_set.is_empty() {
		return BTreeSet::new();
	}
	graph
		.table_list()
		.iter()
		.enumerate()
		.flat_map(|(at, table)| {
			(0..table.member_list.len().max(1))
				.filter(move |member| graph.has_member(at, *member))
				.flat_map(|member| table.wanted_by(member))
				.filter_map(|name| table.name(*name))
		})
		.filter(|name| weak_set.contains(name))
		.collect()
}
