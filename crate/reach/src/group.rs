use object::{Digest, Encoder};

use crate::definition_map::LinkedDefinition;
use crate::held_name::Holding;

#[derive(Debug)]
pub(crate) struct Group {
	pub is_choice: bool,
	pub must_be_even: bool,
	pub name: Digest,
	pub node_list: Vec<u32>,
	pub own: Digest,
	pub shape_list: Vec<(u64, bool)>,
}

pub(crate) fn choice(
	name: Digest,
	definition_list: &[LinkedDefinition<'_>],
	holding: &Holding,
) -> Group {
	let is_held = |position: usize| match holding {
		Holding::Absent | Holding::Foreign | Holding::Unknown => true,
		Holding::Held(position_list) => position_list.contains(&position),
	};
	let held_list: Vec<&LinkedDefinition<'_>> = definition_list
		.iter()
		.enumerate()
		.filter(|(position, _)| is_held(*position))
		.map(|(_, definition)| definition)
		.collect();
	let mut encoder = Encoder::default();
	encoder.restart("choice");
	for definition in &held_list {
		encoder.push_tag(u8::from(definition.is_indirect));
		encoder.push_number(definition.offset);
	}
	Group {
		is_choice: true,
		must_be_even: *holding != Holding::Absent,
		name,
		node_list: held_list.iter().map(|definition| definition.node).collect(),
		own: encoder.digest(),
		shape_list: held_list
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
