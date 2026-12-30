use object::{Binding, Digest, Encoder};

use crate::definition_map::LinkedDefinition;

#[derive(Debug)]
pub(crate) struct Group {
	pub is_choice: bool,
	pub node_list: Vec<u32>,
	pub own: Digest,
	pub shape_list: Vec<(u64, bool)>,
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
