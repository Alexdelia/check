use std::collections::BTreeSet;
use std::ops::Range;

use crate::Unreadable;
use crate::dynamic::dynamic;
use crate::dynamic_name::dynamic_name;
use crate::elf::{PROGRAM_KIND_LIST, RawSection, named_list, raw_section_list, section_table};
use crate::relocated::relocated_list;
use crate::section::Section;
use crate::start_slot::{StartSlot, slot_list};
use crate::symbol::{Symbol, SymbolPlace};
use crate::symbol_table::{has_symbol_table, symbol_list};
use crate::text_table::TextTable;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LinkedProgram<'content> {
	pub adopted_list: Vec<&'content [u8]>,
	pub exported_list: Vec<&'content [u8]>,
	pub folder_list: Vec<&'content [u8]>,
	pub has_name_table: bool,
	pub imported_set: BTreeSet<&'content [u8]>,
	pub name_list: Vec<PlacedName<'content>>,
	pub needed_list: Vec<&'content [u8]>,
	pub relocated_list: Vec<u64>,
	pub section_list: Vec<PlacedSection<'content>>,
	pub slot_list: Vec<StartSlot<'content>>,
	pub thread_gap: Range<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlacedName<'content> {
	pub address: u64,
	pub file: Option<&'content [u8]>,
	pub is_hidden: bool,
	pub is_local: bool,
	pub name: &'content [u8],
	pub size: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlacedSection<'content> {
	pub address: u64,
	pub content: &'content [u8],
	pub name: &'content [u8],
	pub size: u64,
}

pub fn linked_program(content: &[u8]) -> Result<LinkedProgram<'_>, Unreadable> {
	let table = section_table(content, &PROGRAM_KIND_LIST)?;
	let raw_list = raw_section_list(content, table.entry_list)?;
	let mut text = TextTable::new(content.len());
	let section_list = named_list(&raw_list, table.name_table, &mut text)?;
	let symbol_list = symbol_list(&raw_list, &mut text)?;
	let found = dynamic(&raw_list, &mut text)?;
	let dynamic_name = dynamic_name(&raw_list, &mut text)?;
	Ok(LinkedProgram {
		adopted_list: dynamic_name.adopted_list,
		exported_list: dynamic_name.exported_list,
		folder_list: found.folder_list,
		has_name_table: has_symbol_table(&raw_list),
		imported_set: dynamic_name.imported_set,
		name_list: name_list(&symbol_list, thread_start(&raw_list)),
		needed_list: found.needed_list,
		relocated_list: relocated_list(&raw_list)?,
		section_list: placed_list(&raw_list, &section_list),
		slot_list: slot_list(&raw_list, &section_list, &mut text)?,
		thread_gap: thread_gap(&raw_list),
	})
}

fn name_list<'content>(
	symbol_list: &[Symbol<'content>],
	thread_start: u64,
) -> Vec<PlacedName<'content>> {
	let mut file = None;
	let mut found = Vec::with_capacity(symbol_list.len());
	for symbol in symbol_list {
		if symbol.is_file() {
			file = Some(symbol.name).filter(|name| !name.is_empty());
			continue;
		}
		if symbol.is_section() || symbol.name.is_empty() || symbol.place == SymbolPlace::Undefined {
			continue;
		}
		let base = if symbol.is_of_thread() {
			thread_start
		} else {
			0
		};
		found.push(PlacedName {
			address: symbol.value.wrapping_add(base),
			file: file.filter(|_| symbol.is_local()),
			is_hidden: symbol.is_hidden,
			is_local: symbol.is_local(),
			name: symbol.name,
			size: symbol.size,
		});
	}
	found
}

fn placed_list<'content>(
	raw_list: &[RawSection<'content>],
	section_list: &[Section<'content>],
) -> Vec<PlacedSection<'content>> {
	let mut found: Vec<PlacedSection<'_>> = raw_list
		.iter()
		.zip(section_list)
		.filter(|(_, section)| {
			section.is_allocated() && !(section.is_of_thread() && section.content.is_empty())
		})
		.map(|(raw, section)| PlacedSection {
			address: raw.address,
			content: section.content,
			name: section.name,
			size: section.size,
		})
		.collect();
	found.sort_by_key(|section| (section.address, section.size));
	found
}

fn thread_gap(raw_list: &[RawSection<'_>]) -> Range<u64> {
	raw_list
		.iter()
		.filter(|raw| raw.section.is_of_thread() && raw.section.content.is_empty())
		.map(|raw| raw.address..raw.address.saturating_add(raw.section.size))
		.reduce(|known, next| known.start.min(next.start)..known.end.max(next.end))
		.unwrap_or_default()
}

fn thread_start(raw_list: &[RawSection<'_>]) -> u64 {
	raw_list
		.iter()
		.filter(|raw| raw.section.is_of_thread())
		.map(|raw| raw.address)
		.min()
		.unwrap_or(0)
}
