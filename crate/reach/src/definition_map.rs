use std::collections::BTreeMap;
use std::sync::Arc;

use object::{AtomTable, Binding, Digest, DigestMap};

use crate::Undecided;

#[derive(Clone, Copy, Debug)]
pub(crate) struct LinkedDefinition {
	pub binding: Binding,
	pub is_indirect: bool,
	pub node: u32,
	pub offset: u64,
}

impl LinkedDefinition {
	pub(crate) const fn is_plain(&self) -> bool {
		self.offset == 0 && !self.is_indirect
	}
}

#[derive(Debug, Default)]
pub(crate) struct DefinitionMap {
	pub first_map: DigestMap<LinkedDefinition>,
	pub several_map: BTreeMap<Digest, Vec<LinkedDefinition>>,
}

impl DefinitionMap {
	pub(crate) fn new(
		table_list: &[Arc<AtomTable>],
		first_list: &[u32],
	) -> Result<Self, Undecided> {
		let mut found = Self::default();
		found.first_map.reserve(
			table_list
				.iter()
				.map(|table| table.definition_list.len())
				.sum(),
		);
		for (table, first) in table_list.iter().zip(first_list) {
			for definition in &table.definition_list {
				if definition.binding == Binding::Local {
					continue;
				}
				let name = table.name(definition.name).ok_or(Undecided::TooLarge)?;
				found.push(
					name,
					LinkedDefinition {
						binding: definition.binding,
						is_indirect: definition.is_indirect,
						node: first
							.checked_add(definition.atom)
							.ok_or(Undecided::TooLarge)?,
						offset: definition.offset,
					},
				);
			}
		}
		Ok(found)
	}

	fn push(&mut self, name: Digest, definition: LinkedDefinition) {
		if let Some(first) = self.first_map.get(&name) {
			self.several_map
				.entry(name)
				.or_insert_with(|| vec![*first])
				.push(definition);
		} else {
			let _: Option<LinkedDefinition> = self.first_map.insert(name, definition);
		}
	}
}
