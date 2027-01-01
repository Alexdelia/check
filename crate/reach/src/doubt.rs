use std::collections::BTreeMap;

use object::Binding;
use once::KeyEncoder;

use crate::Link;
use crate::atom_graph::AtomGraph;
use crate::link_order::foreign_count_list;
use crate::link_walk::{LINKER_LIST, Linker, MemberPlace, Trust, Walked};
use crate::number::index;

struct Doubt<'graph, 'table> {
	asker_map: BTreeMap<u32, Vec<usize>>,
	certain: Walked,
	foreign_count_list: &'graph [usize],
	graph: &'graph AtomGraph<'table>,
	member_list: Vec<MemberPlace>,
}

impl<'graph, 'table> Doubt<'graph, 'table> {
	fn new(
		graph: &'graph AtomGraph<'table>,
		foreign_count_list: &'graph [usize],
		linker: Linker,
	) -> Self {
		let certain = graph.taken().walked(graph, linker, Trust::MangledName);
		let is_certain = |place| {
			let slot = graph.taken().slot(place);
			slot.and_then(|at| certain.rank_list.get(at).copied().flatten())
				.is_some()
		};
		let member_list: Vec<MemberPlace> = graph
			.table_list()
			.iter()
			.enumerate()
			.flat_map(|(table, found)| {
				(0..found.member_list.len()).map(move |member| MemberPlace { member, table })
			})
			.filter(|place| graph.taken().rank(linker, *place).is_some() && !is_certain(*place))
			.collect();
		let mut asker_map: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
		for (asker, place) in member_list.iter().enumerate() {
			let Some(table) = graph.table_list().get(place.table) else {
				continue;
			};
			for name in table.wanted_by(place.member) {
				if let Some(node) = graph.meaning(place.table, *name) {
					asker_map.entry(node).or_default().push(asker);
				}
			}
		}
		Self {
			asker_map,
			certain,
			foreign_count_list,
			graph,
			member_list,
		}
	}

	fn push(&self, encoder: &mut KeyEncoder) {
		encoder.push_count(self.member_list.len());
		for place in &self.member_list {
			let Some(table) = self.graph.table_list().get(place.table) else {
				continue;
			};
			for definition in table.defined_by(place.member) {
				if definition.binding == Binding::Local {
					continue;
				}
				if let Some(node) = self.graph.meaning(place.table, definition.name) {
					let name = table.name(definition.name).unwrap_or_default();
					encoder.push_byte_list(&name.to_byte_array());
					self.push_asker_list(encoder, node);
				}
			}
			encoder.push_text("member");
		}
	}

	fn push_asker_list(&self, encoder: &mut KeyEncoder, node: u32) {
		let asked_at = self.certain.asked_at_list.get(index(node)).copied();
		if let Some(table) = asked_at.flatten() {
			encoder.push_text("certain");
			encoder.push_count(self.foreign_count_list.get(table).copied().unwrap_or(0));
		}
		let asker_list = self.asker_map.get(&node).map_or(&[][..], Vec::as_slice);
		encoder.push_count(asker_list.len());
		for asker in asker_list {
			encoder.push_count(*asker);
		}
	}
}

pub(crate) fn push_doubt(encoder: &mut KeyEncoder, link: &Link, graph: &AtomGraph<'_>) {
	let foreign_count_list = foreign_count_list(link);
	if foreign_count_list.last().is_none_or(|count| *count == 0) {
		return;
	}
	for linker in LINKER_LIST {
		Doubt::new(graph, &foreign_count_list, linker).push(encoder);
	}
}
