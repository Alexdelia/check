use object::{Digest, PartRole};

use crate::atom_graph::{AtomGraph, Edge};
use crate::link_walk::Linker;
use crate::number::index;
use crate::start_name::{MAIN, START};

pub(crate) fn live_list(graph: &AtomGraph<'_>, linker: Linker) -> Vec<bool> {
	let mut found = vec![false; graph.node_count()];
	let mut next_list: Vec<u32> = [MAIN, START]
		.into_iter()
		.filter_map(|name| graph.defined(Digest::of(name)))
		.chain(kept_node_list(graph))
		.collect();
	while let Some(node) = next_list.pop() {
		let Some(is_live) = found.get_mut(index(node)) else {
			continue;
		};
		if *is_live || !graph.is_linked(linker, node) {
			continue;
		}
		*is_live = true;
		if let Some(leader_list) = graph.leader_list(linker, node) {
			next_list.extend(leader_list);
			continue;
		}
		next_list.extend(graph.edge_list(node).filter_map(|edge| match edge {
			Edge::Leaf(_) => None,
			Edge::Node(target) => Some(target),
		}));
	}
	found
}

fn kept_node_list(graph: &AtomGraph<'_>) -> impl Iterator<Item = u32> {
	graph
		.table_list()
		.iter()
		.enumerate()
		.flat_map(move |(at, table)| {
			table
				.part_list
				.iter()
				.filter(|part| part.role != PartRole::Loose)
				.filter_map(move |part| graph.node(at, part.atom))
		})
}
