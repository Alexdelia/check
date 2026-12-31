use std::collections::BTreeMap;

use crate::elf::Elf;
use crate::harness_name::{has_harness_path, is_harness_call};
use crate::layout::{Extent, Layout};
use crate::number::index;
use crate::reference::{Reference, ReferenceTable, ReferenceTarget};
use crate::section::Section;
use crate::symbol_atom::SymbolAtom;

pub(crate) struct OpenAtom {
	pub harness_list: Vec<bool>,
	pub open_list: Vec<bool>,
}

struct Caller<'elf> {
	elf: &'elf Elf<'elf>,
	entry_map: BTreeMap<u32, usize>,
	is_entry_list: Vec<bool>,
	told_list: &'elf [SymbolAtom],
}

impl<'elf> Caller<'elf> {
	fn is_harness(&self, atom: usize, reference: &Reference) -> bool {
		let entry = match reference.target {
			ReferenceTarget::Atom(target) => self.entry_map.get(&target).copied(),
			ReferenceTarget::Name(symbol) | ReferenceTarget::WeakName(symbol) => {
				Some(index(symbol)).filter(|place| self.is_entry_list.get(*place) == Some(&true))
			}
			ReferenceTarget::Absolute(_) | ReferenceTarget::Uncounted | ReferenceTarget::Unread => {
				None
			}
		};
		entry
			.and_then(|symbol| self.elf.symbol_list.get(symbol))
			.is_some_and(|called| {
				self.name_list(atom)
					.any(|name| is_harness_call(name, called.name, called.is_defined()))
			})
	}

	fn name_list(&self, atom: usize) -> impl Iterator<Item = &'elf [u8]> {
		let first = self
			.told_list
			.partition_point(|found| index(found.atom) < atom);
		self.told_list
			.iter()
			.skip(first)
			.take_while(move |found| index(found.atom) == atom)
			.filter_map(|found| Some(self.elf.symbol_list.get(found.symbol)?.name))
	}

	fn new(elf: &'elf Elf<'elf>, told_list: &'elf [SymbolAtom]) -> Self {
		let is_entry_list: Vec<bool> = elf
			.symbol_list
			.iter()
			.map(|symbol| has_harness_path(symbol.name))
			.collect();
		let entry_map = told_list
			.iter()
			.filter(|found| is_entry_list.get(found.symbol) == Some(&true))
			.map(|found| (found.atom, found.symbol))
			.collect();
		Self {
			elf,
			entry_map,
			is_entry_list,
			told_list,
		}
	}
}

pub(crate) fn is_code(elf: &Elf<'_>, extent: Option<&Extent>) -> bool {
	let Some(Extent::Section(span)) = extent else {
		return false;
	};
	elf.section_list
		.get(span.section)
		.is_some_and(Section::is_code)
}

pub(crate) fn open_atom(
	elf: &Elf<'_>,
	layout: &Layout,
	table: &ReferenceTable,
	told_list: &[SymbolAtom],
	is_told_list: &[bool],
) -> OpenAtom {
	let caller = Caller::new(elf, told_list);
	let has_entry = caller.is_entry_list.contains(&true);
	let harness_list: Vec<bool> = (0..layout.extent_list.len())
		.map(|atom| {
			has_entry
				&& is_code(elf, layout.extent_list.get(atom))
				&& table
					.list(atom)
					.iter()
					.any(|reference| caller.is_harness(atom, reference))
		})
		.collect();
	let mut open_list = harness_list.clone();
	for (atom, _) in harness_list.iter().enumerate().filter(|(_, found)| **found) {
		for reference in table.list(atom) {
			if let ReferenceTarget::Atom(target) = reference.target
				&& !is_code(elf, layout.extent_list.get(index(target)))
				&& is_told_list.get(index(target)) == Some(&false)
				&& let Some(place) = open_list.get_mut(index(target))
			{
				*place = true;
			}
		}
	}
	OpenAtom {
		harness_list,
		open_list,
	}
}
