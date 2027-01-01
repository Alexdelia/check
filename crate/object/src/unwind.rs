use std::collections::BTreeMap;

use crate::Unreadable;
use crate::elf::Elf;
use crate::layout::{Extent, Layout, Place, Span};
use crate::number::{index, u32_at, wide};
use crate::section::SectionRole;
use crate::symbol::SymbolPlace;

const COMMON_AT: usize = 4;
const EXTENDED_SIZE: u32 = u32::MAX;
const FUNCTION_AT: usize = 8;
const SIZE_WIDTH: usize = 4;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unwind {
	pub common: u32,
	pub function: u32,
	pub inner: u64,
	pub record: u32,
}

pub(crate) fn unwind_list(elf: &Elf<'_>, layout: &mut Layout) -> Result<Vec<Unwind>, Unreadable> {
	let mut found = Vec::new();
	for (at, section) in elf.section_list.iter().enumerate() {
		if section.role() == SectionRole::Unwind {
			read_section(elf, layout, at, section.content, &mut found)?;
		}
	}
	found.sort_by_key(|unwind| (unwind.function, unwind.inner));
	Ok(found)
}

fn function_place(
	elf: &Elf<'_>,
	layout: &Layout,
	section: usize,
	record: usize,
) -> Result<Place, Unreadable> {
	let offset = wide(record.saturating_add(FUNCTION_AT));
	let list = elf
		.relocation_table
		.get(section)
		.ok_or(Unreadable::Broken)?;
	let relocation = list
		.get(list.partition_point(|relocation| relocation.offset < offset))
		.filter(|relocation| relocation.offset == offset)
		.ok_or(Unreadable::Broken)?;
	let symbol = elf
		.symbol_list
		.get(relocation.symbol)
		.ok_or(Unreadable::Broken)?;
	let SymbolPlace::Section(function) = symbol.place else {
		return Err(Unreadable::Broken);
	};
	Ok(layout.place(
		function,
		symbol.value.wrapping_add_signed(relocation.addend),
	))
}

fn read_section(
	elf: &Elf<'_>,
	layout: &mut Layout,
	section: usize,
	content: &[u8],
	found: &mut Vec<Unwind>,
) -> Result<(), Unreadable> {
	let mut common_map = BTreeMap::new();
	let mut start = 0_usize;
	while start < content.len() {
		let size = u32_at(content, start)?;
		let body = start.saturating_add(SIZE_WIDTH);
		let end = body.saturating_add(index(size));
		if size == EXTENDED_SIZE || end > content.len() {
			return Err(Unreadable::Broken);
		}
		if size > 0 {
			let extent = Extent::Record(Span {
				end: wide(end),
				section,
				start: wide(start.saturating_add(FUNCTION_AT)),
			});
			let back = index(u32_at(content, start.saturating_add(COMMON_AT))?);
			if back == 0 {
				let _: Option<u32> = common_map.insert(start, layout.add(extent)?);
			} else {
				let common = body
					.checked_sub(back)
					.and_then(|at| common_map.get(&at))
					.ok_or(Unreadable::Broken)?;
				if let Place::Atom(spot) = function_place(elf, layout, section, start)? {
					found.push(Unwind {
						common: *common,
						function: spot.atom,
						inner: spot.inner,
						record: layout.add(extent)?,
					});
				}
			}
		}
		start = end;
	}
	Ok(())
}
