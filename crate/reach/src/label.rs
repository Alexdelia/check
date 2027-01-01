use std::collections::{BTreeMap, BTreeSet};

use object::{Digest, DigestMap, Encoder, without_crate_hash};

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;

pub(crate) struct LabelMap {
	pub label_map: BTreeMap<u32, String>,
	pub node_map: DigestMap<Vec<u32>>,
}

impl LabelMap {
	pub(crate) fn new(graph: &AtomGraph<'_>, fold: &mut Fold<'_, '_>) -> Result<Self, Undecided> {
		let mut name_map: BTreeMap<u32, String> = BTreeMap::new();
		let mut node_map: DigestMap<Vec<u32>> = DigestMap::default();
		for (at, table) in graph.table_list().iter().enumerate() {
			for definition in &table.definition_list {
				let Some(node) = graph.node(at, definition.atom) else {
					continue;
				};
				if !graph.atom(node).is_some_and(|(_, _, atom)| atom.is_flagged) {
					continue;
				}
				let text = table.text(definition.name);
				let node_list = node_map.entry(Digest::of(text)).or_default();
				if !node_list.contains(&node) {
					node_list.push(node);
				}
				let name = String::from_utf8_lossy(&without_crate_hash(text)).into_owned();
				let _: &mut String = name_map
					.entry(node)
					.and_modify(|known| {
						if name < *known {
							known.clone_from(&name);
						}
					})
					.or_insert(name);
			}
		}
		let mut reach_map: BTreeMap<&str, BTreeSet<Digest>> = BTreeMap::new();
		for (node, name) in &name_map {
			let _: bool = reach_map
				.entry(name)
				.or_default()
				.insert(fold.reach(*node)?);
		}
		let mut label_map = BTreeMap::new();
		for (node, name) in &name_map {
			let is_even = reach_map
				.get(name.as_str())
				.is_some_and(|reach_set| reach_set.len() == 1);
			let label = if is_even {
				name.clone()
			} else {
				let reach = u128::from_le_bytes(fold.reach(*node)?.to_byte_array());
				format!("{name}#{reach:032x}")
			};
			drop(label_map.insert(*node, label));
		}
		Ok(Self {
			label_map,
			node_map,
		})
	}
}

pub(crate) fn label_digest(label: &str) -> Digest {
	let mut encoder = Encoder::default();
	encoder.restart("label");
	encoder.push_byte_list(label.as_bytes());
	encoder.digest()
}
