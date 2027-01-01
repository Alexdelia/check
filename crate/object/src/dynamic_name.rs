use std::collections::BTreeSet;

use crate::Unreadable;
use crate::elf::{RawSection, UNKNOWN_RELOCATION_KIND_LIST};
use crate::number::{index, u16_at, u32_at, u64_at};
use crate::relocation::ENTRY_SIZE as RELOCATION_SIZE;
use crate::start_slot::{PACKED_RELOCATION_KIND_LIST, RELOCATION_KIND};
use crate::symbol_table::ENTRY_SIZE as SYMBOL_SIZE;
use crate::text_table::TextTable;

const COPY_KIND: u32 = 5;
const DYNAMIC_SYMBOL_TABLE_KIND: u32 = 11;
const KIND_AT: usize = 8;
const PLACE_AT: usize = 6;
const SYMBOL_AT: usize = 12;
const VALUE_AT: usize = 8;

#[derive(Default)]
pub(crate) struct DynamicName<'content> {
	pub adopted_list: Vec<&'content [u8]>,
	pub exported_list: Vec<&'content [u8]>,
	pub imported_set: BTreeSet<&'content [u8]>,
}

pub(crate) fn dynamic_name<'content>(
	raw_list: &[RawSection<'content>],
	text: &mut TextTable,
) -> Result<DynamicName<'content>, Unreadable> {
	let mut found = DynamicName::default();
	for (at, table) in raw_list
		.iter()
		.enumerate()
		.filter(|(_, raw)| raw.section.kind == DYNAMIC_SYMBOL_TABLE_KIND)
	{
		let copied_set = copied_set(raw_list, at)?;
		let name_table = raw_list
			.get(table.link)
			.ok_or(Unreadable::Broken)?
			.section
			.content;
		for (position, entry) in table
			.section
			.content
			.as_chunks::<SYMBOL_SIZE>()
			.0
			.iter()
			.enumerate()
		{
			let is_defined = u16_at(entry, PLACE_AT)? != 0;
			let is_adopted =
				copied_set.contains(&position) || !is_defined && u64_at(entry, VALUE_AT)? != 0;
			let name = text.name(name_table, u32_at(entry, 0)?)?;
			if name.is_empty() {
				continue;
			}
			if is_adopted {
				found.adopted_list.push(name);
			} else if is_defined {
				found.exported_list.push(name);
			} else {
				let _: bool = found.imported_set.insert(name);
			}
		}
	}
	found.adopted_list.sort_unstable();
	Ok(found)
}

fn copied_set(
	raw_list: &[RawSection<'_>],
	symbol_table: usize,
) -> Result<BTreeSet<usize>, Unreadable> {
	let mut found = BTreeSet::new();
	for raw in raw_list
		.iter()
		.filter(|raw| raw.section.is_allocated() && raw.link == symbol_table)
	{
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
			if u32_at(entry, KIND_AT)? == COPY_KIND {
				let _: bool = found.insert(index(u32_at(entry, SYMBOL_AT)?));
			}
		}
	}
	Ok(found)
}
