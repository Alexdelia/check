use std::collections::BTreeMap;
use std::slice;
use std::sync::Arc;

use object::{AtomTable, Binding, Digest, DigestMap};

use crate::Undecided;
use crate::table_print::TablePrint;

#[derive(Clone, Copy, Debug)]
pub(crate) struct LinkedDefinition<'table> {
	pub is_indirect: bool,
	pub node: u32,
	pub offset: u64,
	pub print: Option<TablePrint<'table>>,
}

impl LinkedDefinition<'_> {
	pub(crate) const fn is_plain(&self) -> bool {
		self.offset == 0 && !self.is_indirect
	}
}

#[derive(Debug, Default)]
pub(crate) struct DefinitionMap<'table> {
	pub first_map: DigestMap<LinkedDefinition<'table>>,
	pub several_map: BTreeMap<Digest, Vec<LinkedDefinition<'table>>>,
}

impl<'table> DefinitionMap<'table> {
	pub(crate) fn new(
		table_list: &'table [Arc<AtomTable>],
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
						is_indirect: definition.is_indirect,
						node: first
							.checked_add(definition.atom)
							.ok_or(Undecided::TooLarge)?,
						offset: definition.offset,
						print: TablePrint::new(table, definition.print),
					},
				);
			}
		}
		Ok(found)
	}

	pub(crate) fn of(&self, name: Digest) -> &[LinkedDefinition<'table>] {
		self.several_map.get(&name).map_or_else(
			|| self.first_map.get(&name).map_or(&[][..], slice::from_ref),
			Vec::as_slice,
		)
	}

	fn push(&mut self, name: Digest, definition: LinkedDefinition<'table>) {
		if let Some(first) = self.first_map.get(&name) {
			self.several_map
				.entry(name)
				.or_insert_with(|| vec![*first])
				.push(definition);
		} else {
			let _: Option<LinkedDefinition<'_>> = self.first_map.insert(name, definition);
		}
	}
}
