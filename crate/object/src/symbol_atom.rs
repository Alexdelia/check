use std::collections::BTreeSet;

use crate::elf::Elf;
use crate::layout::{Common, Extent, Layout, Place};
use crate::number::{index, size, u64_at};
use crate::symbol::{Symbol, SymbolPlace};
use crate::{Unreadable, is_mangled};

const ENTRY_MARK: u64 = 1;
const FLAG_LIST_NAME: &[u8] = b"__sancov_pcs";
const FLAG_WIDTH: u64 = 16;
const MARK_AT: u64 = 8;
const TOOL_PREFIX_LIST: [&[u8]; 3] = [b"__llvm_prf", b"__llvm_profile_", b"sancov."];

#[derive(Clone, Copy, Debug)]
pub(crate) struct SymbolAtom {
	pub atom: u32,
	pub offset: u64,
	pub symbol: usize,
}

pub(crate) fn flag_list(
	elf: &Elf<'_>,
	layout: &Layout,
	symbol_atom_list: &[SymbolAtom],
) -> Vec<bool> {
	let flagged_set = flagged_set(elf, layout);
	let mut found = vec![None; layout.extent_list.len()];
	for symbol_atom in symbol_atom_list {
		let is_function = elf
			.symbol_list
			.get(symbol_atom.symbol)
			.is_some_and(Symbol::is_function);
		if is_function && let Some(place) = found.get_mut(index(symbol_atom.atom)) {
			let is_flagged = flagged_set.contains(&(symbol_atom.atom, symbol_atom.offset));
			*place = Some(is_flagged && *place != Some(false));
		}
	}
	found.into_iter().map(|flag| flag == Some(true)).collect()
}

fn flagged_set(elf: &Elf<'_>, layout: &Layout) -> BTreeSet<(u32, u64)> {
	let mut found = BTreeSet::new();
	for (section, relocation_table) in elf.section_list.iter().zip(&elf.relocation_table) {
		if section.name != FLAG_LIST_NAME {
			continue;
		}
		for relocation in relocation_table {
			let mark = size(relocation.offset.saturating_add(MARK_AT))
				.and_then(|at| u64_at(section.content, at));
			let is_entry =
				relocation.offset.is_multiple_of(FLAG_WIDTH) && mark.is_ok_and(is_entry_mark);
			if is_entry
				&& let Some(symbol) = elf.symbol_list.get(relocation.symbol)
				&& let SymbolPlace::Section(function) = symbol.place
				&& let Place::Atom(spot) = layout.place(
					function,
					symbol.value.wrapping_add_signed(relocation.addend),
				) {
				let _: bool = found.insert((spot.atom, spot.inner));
			}
		}
	}
	found
}

const fn is_entry_mark(mark: u64) -> bool {
	mark & ENTRY_MARK != 0
}

pub(crate) fn is_of_tool(symbol: &Symbol<'_>) -> bool {
	TOOL_PREFIX_LIST
		.iter()
		.any(|prefix| symbol.name.starts_with(prefix))
}

pub(crate) fn is_told(symbol: &Symbol<'_>) -> bool {
	!symbol.name.is_empty()
		&& !is_of_tool(symbol)
		&& (!symbol.is_local() || is_mangled(symbol.name))
}

pub(crate) fn symbol_atom_list(
	elf: &Elf<'_>,
	layout: &mut Layout,
) -> Result<Vec<SymbolAtom>, Unreadable> {
	let mut found = Vec::new();
	for (position, symbol) in elf.symbol_list.iter().enumerate() {
		if symbol.is_section() || symbol.is_file() {
			continue;
		}
		let place = match symbol.place {
			SymbolPlace::Undefined => None,
			SymbolPlace::Section(section) => match layout.place(section, symbol.value) {
				Place::Atom(spot) => Some((spot.atom, spot.inner)),
				Place::Uncounted | Place::Unread => None,
			},
			SymbolPlace::Absolute if symbol.is_local() => None,
			SymbolPlace::Absolute => Some((layout.add(Extent::Absolute(symbol.value))?, 0)),
			SymbolPlace::Common => Some((
				layout.add(Extent::Common(Common {
					align: symbol.value,
					size: symbol.size,
				}))?,
				0,
			)),
		};
		found.extend(place.map(|(atom, offset)| SymbolAtom {
			atom,
			offset,
			symbol: position,
		}));
	}
	Ok(found)
}
