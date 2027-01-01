use std::collections::BTreeMap;

use object::{Digest, Encoder, Target};

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::group::Group;
use crate::number::small;

pub(crate) type WeakPlace = (u32, u32);

pub(crate) fn weak_group_list(graph: &AtomGraph<'_>) -> Result<Vec<(WeakPlace, Group)>, Undecided> {
	let mut weak_map: BTreeMap<WeakPlace, Digest> = BTreeMap::new();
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
	if !weak_map.is_empty() && !graph.held().has_name_table() {
		return Err(Undecided::NoNameTable);
	}
	let needed = graph.held().needed();
	Ok(weak_map
		.into_iter()
		.map(|((at, name), id)| {
			let node = usize::try_from(at)
				.ok()
				.and_then(|table| graph.meaning(table, name));
			let mut encoder = Encoder::default();
			encoder.restart("weak");
			let count = graph.held().place_count(id);
			encoder.push_count(count.local);
			encoder.push_count(count.shared);
			if node.is_none() {
				encoder.push_digest(id);
				encoder.push_digest(needed);
			}
			let group = Group {
				is_choice: false,
				must_be_even: false,
				name: id,
				node_list: node.into_iter().collect(),
				own: encoder.digest(),
				shape_list: Vec::new(),
			};
			((at, name), group)
		})
		.collect())
}
