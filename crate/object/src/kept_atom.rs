use crate::elf::Elf;
use crate::layout::Layout;
use crate::number::{index, small};
use crate::open_atom::OpenAtom;
use crate::reference::{ReferenceTable, ReferenceTarget};
use crate::symbol_atom::SymbolAtom;
use crate::unwind::Unwind;
use crate::{Digest, Unreadable, is_mangled};

pub(crate) fn is_kept_list(
	known_list: &[Option<Digest>],
	unwind_list: &[Unwind],
	wanted_list: impl Iterator<Item = usize>,
) -> Vec<bool> {
	let mut found: Vec<bool> = known_list.iter().map(Option::is_none).collect();
	for unwind in unwind_list {
		mark(&mut found, index(unwind.record), false);
	}
	for atom in wanted_list {
		mark(&mut found, atom, true);
	}
	found
}

pub(crate) fn is_told_list(layout: &Layout, told_list: &[SymbolAtom]) -> Vec<bool> {
	let mut found = vec![false; layout.extent_list.len()];
	for told in told_list {
		mark(&mut found, index(told.atom), true);
	}
	found
}

fn mark(list: &mut [bool], atom: usize, value: bool) {
	if let Some(place) = list.get_mut(atom) {
		*place = value;
	}
}

pub(crate) fn open_target_list(
	open: &OpenAtom,
	table: &ReferenceTable,
) -> impl Iterator<Item = usize> {
	open.open_list
		.iter()
		.enumerate()
		.filter(|(_, is_open)| **is_open)
		.flat_map(|(atom, _)| table.list(atom))
		.filter_map(|reference| match reference.target {
			ReferenceTarget::Atom(target) => Some(index(target)),
			ReferenceTarget::Absolute(_)
			| ReferenceTarget::Name(_)
			| ReferenceTarget::Uncounted
			| ReferenceTarget::Unread
			| ReferenceTarget::WeakName(_) => None,
		})
}

pub(crate) fn path_list(elf: &Elf<'_>, told_list: &[SymbolAtom], count: usize) -> Vec<bool> {
	let mut found = vec![false; count];
	for told in told_list {
		if elf
			.symbol_list
			.get(told.symbol)
			.is_some_and(|symbol| is_mangled(symbol.name))
		{
			mark(&mut found, index(told.atom), true);
		}
	}
	found
}

pub(crate) fn place_list(is_kept_list: &[bool]) -> Result<Vec<Option<u32>>, Unreadable> {
	let mut next = 0_usize;
	is_kept_list
		.iter()
		.map(|is_kept| {
			if !is_kept {
				return Ok(None);
			}
			let place = small(next)?;
			next = next.saturating_add(1);
			Ok(Some(place))
		})
		.collect()
}
