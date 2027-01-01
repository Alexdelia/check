use crate::Unreadable;
use crate::elf::{RawSection, UNKNOWN_RELOCATION_KIND_LIST};
use crate::number::{index, u16_at, u32_at, u64_at, wide};
use crate::relocation::{ENTRY_SIZE as RELOCATION_SIZE, POINTER_KIND};
use crate::section::Section;
use crate::symbol_table::ENTRY_SIZE as SYMBOL_SIZE;
use crate::text_table::TextTable;

const ADDEND_AT: usize = 16;
const ADDRESS_KIND_LIST: [u32; 2] = [8, 37];
const EMPTY_LIST: [u64; 2] = [0, u64::MAX];
const IMPORT_KIND: u32 = 6;
const KIND_AT: usize = 8;
pub(crate) const PACKED_RELOCATION_KIND_LIST: [u32; 2] = [0x6000_0001, 0x6000_0002];
const POINTER_SIZE: usize = 8;
pub(crate) const RELOCATION_KIND: u32 = 4;
const SYMBOL_AT: usize = 12;
const SYMBOL_PLACE_AT: usize = 6;
const SYMBOL_VALUE_AT: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotTarget<'content> {
	Address(u64),
	Import(&'content [u8]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StartSlot<'content> {
	pub section: &'content [u8],
	pub target: SlotTarget<'content>,
}

pub(crate) fn slot_list<'content>(
	raw_list: &[RawSection<'content>],
	section_list: &[Section<'content>],
	text: &mut TextTable,
) -> Result<Vec<StartSlot<'content>>, Unreadable> {
	let mut found = written_list(raw_list, section_list)?;
	if found.is_empty() {
		return Ok(Vec::new());
	}
	let mut place_list: Vec<(u64, usize)> = found
		.iter()
		.enumerate()
		.map(|(at, (address, _))| (*address, at))
		.collect();
	place_list.sort_unstable();
	for raw in raw_list.iter().filter(|raw| raw.section.is_allocated()) {
		let kind = raw.section.kind;
		if UNKNOWN_RELOCATION_KIND_LIST.contains(&kind)
			|| PACKED_RELOCATION_KIND_LIST.contains(&kind)
		{
			return Err(Unreadable::UnknownRelocation(kind));
		}
		if kind != RELOCATION_KIND {
			continue;
		}
		for entry in raw.section.content.as_chunks::<RELOCATION_SIZE>().0 {
			let offset = u64_at(entry, 0)?;
			let first = place_list.partition_point(|(address, _)| *address < offset);
			if let Some((_, at)) = place_list
				.get(first)
				.filter(|(address, _)| *address == offset)
				&& let Some((_, slot)) = found.get_mut(*at)
			{
				slot.target = relocated(entry, raw, raw_list, text)?;
			}
		}
	}
	Ok(found
		.into_iter()
		.map(|(_, slot)| slot)
		.filter(|slot| !matches!(slot.target, SlotTarget::Address(to) if EMPTY_LIST.contains(&to)))
		.collect())
}

fn written_list<'content>(
	raw_list: &[RawSection<'content>],
	section_list: &[Section<'content>],
) -> Result<Vec<(u64, StartSlot<'content>)>, Unreadable> {
	let mut found = Vec::new();
	for (raw, section) in raw_list.iter().zip(section_list) {
		if !section.holds_start_pointer() {
			continue;
		}
		for (at, pointer) in section
			.content
			.as_chunks::<POINTER_SIZE>()
			.0
			.iter()
			.enumerate()
		{
			let offset = wide(at.saturating_mul(POINTER_SIZE));
			let address = raw.address.checked_add(offset).ok_or(Unreadable::Broken)?;
			let slot = StartSlot {
				section: section.name,
				target: SlotTarget::Address(u64::from_le_bytes(*pointer)),
			};
			found.push((address, slot));
		}
	}
	Ok(found)
}

fn relocated<'content>(
	entry: &[u8],
	table: &RawSection<'content>,
	raw_list: &[RawSection<'content>],
	text: &mut TextTable,
) -> Result<SlotTarget<'content>, Unreadable> {
	let kind = u32_at(entry, KIND_AT)?;
	let addend = u64_at(entry, ADDEND_AT)?;
	if ADDRESS_KIND_LIST.contains(&kind) {
		return Ok(SlotTarget::Address(addend));
	}
	if kind != POINTER_KIND && kind != IMPORT_KIND {
		return Err(Unreadable::UnknownRelocation(kind));
	}
	let name_list = raw_list.get(table.link).ok_or(Unreadable::Broken)?;
	let symbol = index(u32_at(entry, SYMBOL_AT)?);
	let found = name_list
		.section
		.content
		.as_chunks::<SYMBOL_SIZE>()
		.0
		.get(symbol)
		.ok_or(Unreadable::Broken)?;
	if u16_at(found, SYMBOL_PLACE_AT)? != 0 {
		return Ok(SlotTarget::Address(
			u64_at(found, SYMBOL_VALUE_AT)?.wrapping_add(addend),
		));
	}
	let text_table = raw_list
		.get(name_list.link)
		.ok_or(Unreadable::Broken)?
		.section
		.content;
	Ok(SlotTarget::Import(
		text.name(text_table, u32_at(found, 0)?)?,
	))
}
