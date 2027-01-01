use std::collections::BTreeMap;

use crate::elf::Elf;
use crate::print::{LONGEST, symbol_print};
use crate::relocation::Relocation;
use crate::symbol::SymbolPlace;
use crate::table_builder::TableBuilder;
use crate::{Aim, Unreadable};

const ABSOLUTE_KIND_LIST: [u32; 2] = [10, 11];
const FIELD_SIZE: u64 = 4;
const RELATIVE_KIND_LIST: [u32; 2] = [2, 4];

#[derive(Default)]
pub(crate) struct AimReader {
	print_map: BTreeMap<usize, u32>,
}

impl AimReader {
	fn aim(
		&mut self,
		elf: &Elf<'_>,
		builder: &mut TableBuilder,
		relocation: &Relocation,
		start: u64,
	) -> Result<Option<Aim>, Unreadable> {
		let is_relative = RELATIVE_KIND_LIST.contains(&relocation.kind);
		if !is_relative && !ABSOLUTE_KIND_LIST.contains(&relocation.kind) {
			return Ok(None);
		}
		let Some((section, value)) = own_section(elf, relocation) else {
			return Ok(None);
		};
		let Ok(at) = u32::try_from(relocation.offset.saturating_sub(start)) else {
			return Ok(None);
		};
		let print = if let Some(known) = self.print_map.get(&section) {
			*known
		} else {
			let size = elf.section_list.get(section).map_or(0, |found| found.size);
			let added = builder.add_print(symbol_print(elf, section, 0, size))?;
			let _: Option<u32> = self.print_map.insert(section, added);
			added
		};
		Ok(Some(Aim {
			at,
			is_relative,
			print,
			shift: value.wrapping_add_signed(relocation.addend),
		}))
	}

	pub(crate) fn aim_list(
		&mut self,
		elf: &Elf<'_>,
		builder: &mut TableBuilder,
		section: usize,
		(start, size): (u64, u64),
	) -> Result<Vec<Aim>, Unreadable> {
		let relocation_list = elf
			.relocation_table
			.get(section)
			.map_or(&[][..], Vec::as_slice);
		let first = relocation_list.partition_point(|relocation| relocation.offset < start);
		let end = start.saturating_add(size.min(LONGEST));
		let mut found = Vec::new();
		for relocation in relocation_list
			.iter()
			.skip(first)
			.take_while(|relocation| relocation.offset.saturating_add(FIELD_SIZE) <= end)
		{
			found.extend(self.aim(elf, builder, relocation, start)?);
		}
		Ok(found)
	}
}

fn own_section(elf: &Elf<'_>, relocation: &Relocation) -> Option<(usize, u64)> {
	let symbol = elf.symbol_list.get(relocation.symbol)?;
	let SymbolPlace::Section(section) = symbol.place else {
		return None;
	};
	let is_whole = elf.section_list.get(section)?.stays_whole();
	(symbol.is_local() && is_whole).then_some((section, symbol.value))
}
