use object::{Binding, Digest, Encoder};

use crate::atom_graph::AtomGraph;
use crate::definition_map::LinkedDefinition;
use crate::link_walk::{LINKER_LIST, Linker};

#[derive(Debug)]
pub(crate) struct Group {
	pub is_choice: bool,
	pub is_weak_list: Vec<bool>,
	pub node_list: Vec<u32>,
	pub own: Digest,
	pub shape_list: Vec<(u64, bool)>,
}

impl Group {
	pub(crate) fn leader_list(&self, graph: &AtomGraph<'_>, linker: Linker) -> Vec<usize> {
		let mut found: Vec<(bool, usize, usize)> = self
			.node_list
			.iter()
			.zip(&self.is_weak_list)
			.enumerate()
			.filter_map(|(position, (node, is_weak))| {
				Some((*is_weak, graph.rank(linker, *node)?, position))
			})
			.collect();
		found.sort_unstable();
		let is_weak = found.first().is_some_and(|(weak, _, _)| *weak);
		found.retain(|(weak, _, _)| *weak == is_weak);
		if is_weak {
			found.truncate(1);
		}
		found.into_iter().map(|(_, _, position)| position).collect()
	}

	pub(crate) fn linked(&self, graph: &AtomGraph<'_>) -> Digest {
		let mut encoder = Encoder::default();
		encoder.restart("ways");
		encoder.push_digest(self.own);
		for node in &self.node_list {
			encoder.push_tag(graph.way(*node));
		}
		for linker in LINKER_LIST {
			let leader_list = self.leader_list(graph, linker);
			encoder.push_count(leader_list.len());
			for position in leader_list {
				encoder.push_count(position);
			}
		}
		encoder.digest()
	}
}

pub(crate) fn choice(definition_list: &[LinkedDefinition]) -> Group {
	let mut encoder = Encoder::default();
	encoder.restart("choice");
	for definition in definition_list {
		encoder.push_tag(u8::from(definition.binding == Binding::Weak));
		encoder.push_tag(u8::from(definition.is_indirect));
		encoder.push_number(definition.offset);
	}
	Group {
		is_choice: true,
		is_weak_list: definition_list
			.iter()
			.map(|definition| definition.binding == Binding::Weak)
			.collect(),
		node_list: definition_list
			.iter()
			.map(|definition| definition.node)
			.collect(),
		own: encoder.digest(),
		shape_list: definition_list
			.iter()
			.map(|definition| (definition.offset, definition.is_indirect))
			.collect(),
	}
}

pub(crate) fn shaped((offset, is_indirect): (u64, bool), reach: Digest) -> Digest {
	if offset == 0 && !is_indirect {
		return reach;
	}
	let mut encoder = Encoder::default();
	encoder.restart("part of an atom");
	encoder.push_number(offset);
	encoder.push_tag(u8::from(is_indirect));
	encoder.push_digest(reach);
	encoder.digest()
}
