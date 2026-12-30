use std::collections::BTreeSet;

use crate::elf::Elf;
use crate::layout::{Extent, Layout};
use crate::number::index;
use crate::reference::{Reference, ReferenceTable, ReferenceTarget};
use crate::screen_path;
use crate::section::Section;
use crate::symbol_atom::SymbolAtom;

const HARNESS_MARK: &[u8] = b"test_main";
const HARNESS_CRATE: &str = "test::";
const HARNESS_PATH: &str = "test::test_main";

pub(crate) struct OpenAtom {
	pub harness_list: Vec<bool>,
	pub open_list: Vec<bool>,
}

pub(crate) fn is_code(elf: &Elf<'_>, extent: Option<&Extent>) -> bool {
	let Some(Extent::Section(span)) = extent else {
		return false;
	};
	elf.section_list
		.get(span.section)
		.is_some_and(Section::is_code)
}

fn harness_crate_set(
	elf: &Elf<'_>,
	harness_symbol: &[bool],
	told_list: &[SymbolAtom],
) -> BTreeSet<usize> {
	if !harness_symbol.contains(&true) {
		return BTreeSet::new();
	}
	told_list
		.iter()
		.filter(|found| {
			elf.symbol_list
				.get(found.symbol)
				.and_then(|symbol| screen_path(symbol.name))
				.is_some_and(|path| path.starts_with(HARNESS_CRATE))
		})
		.map(|found| index(found.atom))
		.collect()
}

fn harness_entry_set(harness_symbol: &[bool], told_list: &[SymbolAtom]) -> BTreeSet<u32> {
	told_list
		.iter()
		.filter(|found| harness_symbol.get(found.symbol) == Some(&true))
		.map(|found| found.atom)
		.collect()
}

fn is_harness_name(name: &[u8]) -> bool {
	name.windows(HARNESS_MARK.len())
		.any(|part| part == HARNESS_MARK)
		&& screen_path(name).is_some_and(|path| path.starts_with(HARNESS_PATH))
}

pub(crate) fn open_atom(
	elf: &Elf<'_>,
	layout: &Layout,
	table: &ReferenceTable,
	told_list: &[SymbolAtom],
	is_told_list: &[bool],
) -> OpenAtom {
	let harness_symbol: Vec<bool> = elf
		.symbol_list
		.iter()
		.map(|symbol| is_harness_name(symbol.name))
		.collect();
	let entry_set = harness_entry_set(&harness_symbol, told_list);
	let is_harness = |reference: &Reference| match reference.target {
		ReferenceTarget::Atom(atom) => entry_set.contains(&atom),
		ReferenceTarget::Name(symbol) | ReferenceTarget::WeakName(symbol) => {
			harness_symbol.get(index(symbol)) == Some(&true)
		}
		ReferenceTarget::Absolute(_) | ReferenceTarget::Uncounted | ReferenceTarget::Unread => {
			false
		}
	};
	let count = layout.extent_list.len();
	let inner_set = harness_crate_set(elf, &harness_symbol, told_list);
	let harness_list: Vec<bool> = (0..count)
		.map(|atom| {
			is_code(elf, layout.extent_list.get(atom))
				&& harness_symbol.contains(&true)
				&& table.list(atom).iter().any(is_harness)
				&& !inner_set.contains(&atom)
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
