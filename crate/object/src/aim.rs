use std::collections::BTreeMap;

use crate::elf::Elf;
use crate::print::{LONGEST, symbol_print};
use crate::relocation::Relocation;
use crate::symbol::SymbolPlace;
use crate::table_builder::TableBuilder;
use crate::{Aim, AimTarget, Digest, Print, Unreadable};

const ABSOLUTE_KIND_LIST: [u32; 2] = [10, 11];
const FIELD_SIZE: u64 = 4;
const RELATIVE_KIND_LIST: [u32; 2] = [2, 4];
const REWRITING_KIND_LIST: [u32; 2] = [19, 20];
const REWRITTEN_SIZE: u64 = 12;

#[derive(Default)]
pub(crate) struct AimReader {
	print_map: BTreeMap<usize, u32>,
}

impl AimReader {
	pub(crate) fn add_print(
		&mut self,
		elf: &Elf<'_>,
		builder: &mut TableBuilder,
		print: Print,
		(section, start): (usize, u64),
	) -> Result<u32, Unreadable> {
		let place = (start, u64::from(print.length));
		let aim_list = self.aim_list(elf, builder, section, place)?;
		builder.add_print(Print { aim_list, ..print })
	}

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
		let Ok(at) = u32::try_from(relocation.offset.saturating_sub(start)) else {
			return Ok(None);
		};
		let (target, value) = if let Some((section, value)) = own_section(elf, relocation) {
			let print = self.section_print(elf, builder, section)?;
			(AimTarget::Print(print), value)
		} else if let Some(name) = shared_name(elf, relocation) {
			(
				AimTarget::Name(builder.add_name(Digest::of(name), name)?),
				0,
			)
		} else {
			return Ok(None);
		};
		Ok(Some(Aim {
			at,
			is_relative,
			shift: value.wrapping_add_signed(relocation.addend),
			target,
		}))
	}

	fn aim_list(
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
		let mut ready = 0;
		for relocation in relocation_list
			.iter()
			.skip(first)
			.take_while(|relocation| relocation.offset.saturating_add(FIELD_SIZE) <= end)
		{
			if REWRITING_KIND_LIST.contains(&relocation.kind) {
				ready = relocation.offset.saturating_add(REWRITTEN_SIZE);
			}
			if relocation.offset >= ready {
				found.extend(self.aim(elf, builder, relocation, start)?);
			}
		}
		Ok(found)
	}

	fn section_print(
		&mut self,
		elf: &Elf<'_>,
		builder: &mut TableBuilder,
		section: usize,
	) -> Result<u32, Unreadable> {
		if let Some(known) = self.print_map.get(&section) {
			return Ok(*known);
		}
		let size = elf.section_list.get(section).map_or(0, |found| found.size);
		let added = builder.add_print(symbol_print(elf, section, 0, size))?;
		let _: Option<u32> = self.print_map.insert(section, added);
		Ok(added)
	}
}

fn own_section(elf: &Elf<'_>, relocation: &Relocation) -> Option<(usize, u64)> {
	let symbol = elf.symbol_list.get(relocation.symbol)?;
	let SymbolPlace::Section(section) = symbol.place else {
		return None;
	};
	let is_whole = elf.section_list.get(section)?.stays_whole();
	(symbol.is_local() && !symbol.is_indirect() && is_whole).then_some((section, symbol.value))
}

fn shared_name<'content>(elf: &Elf<'content>, relocation: &Relocation) -> Option<&'content [u8]> {
	let symbol = elf.symbol_list.get(relocation.symbol)?;
	let is_shared = !symbol.is_local() && !symbol.is_indirect() && !symbol.is_of_thread();
	(is_shared && !symbol.name.is_empty()).then_some(symbol.name)
}
