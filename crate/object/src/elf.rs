use crate::Unreadable;
use crate::number::{index, size, u16_at, u32_at, u64_at};
use crate::relocation::{ENTRY_SIZE as RELOCATION_SIZE, Relocation};
use crate::section::Section;
use crate::symbol::Symbol;
use crate::symbol_table::symbol_list;
use crate::text_table::TextTable;

pub(crate) const MAGIC: &[u8] = b"\x7fELF";
const EXTENDED_INDEX: u16 = 0xffff;
pub(crate) const HEADER_SIZE: usize = 0x40;
const KIND_AT: usize = 0x10;
const LITTLE_64_MAGIC: &[u8] = b"\x7fELF\x02\x01";
const MACHINE: u16 = 0x3e;
const MACHINE_AT: usize = 0x12;
const NAME_TABLE_AT: usize = 0x3e;
const NO_BYTE_KIND: u32 = 8;
const OBJECT_KIND: u16 = 1;
const RELOCATION_KIND: u32 = 4;
const SECTION_COUNT_AT: usize = 0x3c;
const SECTION_ENTRY_SIZE: usize = 0x40;
const SECTION_ENTRY_SIZE_AT: usize = 0x3a;
pub(crate) const SECTION_TABLE_AT: usize = 0x28;
pub(crate) const PROGRAM_KIND_LIST: [u16; 2] = [2, 3];
pub(crate) const UNKNOWN_RELOCATION_KIND_LIST: [u32; 2] = [9, 0x4000_0014];

pub(crate) struct Elf<'content> {
	pub relocation_table: Vec<Vec<Relocation>>,
	pub section_list: Vec<Section<'content>>,
	pub symbol_list: Vec<Symbol<'content>>,
}

#[derive(Clone, Copy)]
pub(crate) struct RawSection<'content> {
	pub address: u64,
	pub info: usize,
	pub link: usize,
	pub name_at: u32,
	pub section: Section<'content>,
}

pub(crate) struct SectionTable<'content> {
	pub entry_list: &'content [[u8; SECTION_ENTRY_SIZE]],
	pub name_table: usize,
}

impl<'content> Elf<'content> {
	pub(crate) fn read(content: &'content [u8]) -> Result<Self, Unreadable> {
		let table = section_table(content, &[OBJECT_KIND])?;
		let raw_list = raw_section_list(content, table.entry_list)?;
		let mut text = TextTable::new(content.len());
		let section_list = named_list(&raw_list, table.name_table, &mut text)?;
		let symbol_list = symbol_list(&raw_list, &mut text)?;
		Ok(Self {
			relocation_table: relocation_table(&raw_list, symbol_list.len())?,
			section_list,
			symbol_list,
		})
	}
}

fn content_of<'content>(
	content: &'content [u8],
	entry: &[u8],
	kind: u32,
) -> Result<&'content [u8], Unreadable> {
	if kind == 0 || kind == NO_BYTE_KIND {
		return Ok(&[]);
	}
	let (start, end) = place_of(entry)?;
	content.get(start..end).ok_or(Unreadable::Broken)
}

pub(crate) fn named_list<'content>(
	raw_list: &[RawSection<'content>],
	name_table: usize,
	text: &mut TextTable,
) -> Result<Vec<Section<'content>>, Unreadable> {
	let name_list = raw_list
		.get(name_table)
		.ok_or(Unreadable::Broken)?
		.section
		.content;
	raw_list
		.iter()
		.map(|raw| {
			Ok(Section {
				name: text.name(name_list, raw.name_at)?,
				..raw.section
			})
		})
		.collect()
}

fn raw_section<'content>(
	content: &'content [u8],
	entry: &[u8],
) -> Result<RawSection<'content>, Unreadable> {
	let kind = u32_at(entry, 0x04)?;
	Ok(RawSection {
		address: u64_at(entry, 0x10)?,
		info: index(u32_at(entry, 0x2c)?),
		link: index(u32_at(entry, 0x28)?),
		name_at: u32_at(entry, 0)?,
		section: Section {
			align: u64_at(entry, 0x30)?,
			content: content_of(content, entry, kind)?,
			entry_size: u64_at(entry, 0x38)?,
			flag_set: u64_at(entry, 0x08)?,
			kind,
			name: &[],
			size: u64_at(entry, 0x20)?,
		},
	})
}

pub(crate) fn raw_section_list<'content>(
	content: &'content [u8],
	entry_list: &[[u8; SECTION_ENTRY_SIZE]],
) -> Result<Vec<RawSection<'content>>, Unreadable> {
	let mut free = content.len();
	entry_list
		.iter()
		.map(|entry| {
			let raw = raw_section(content, entry)?;
			free = free
				.checked_sub(raw.section.content.len())
				.ok_or(Unreadable::Broken)?;
			Ok(raw)
		})
		.collect()
}

pub(crate) fn place_of(entry: &[u8]) -> Result<(usize, usize), Unreadable> {
	let start = size(u64_at(entry, 0x18)?)?;
	let end = start.checked_add(size(u64_at(entry, 0x20)?)?);
	end.map(|known| (start, known)).ok_or(Unreadable::Broken)
}

fn relocation_table(
	raw_list: &[RawSection<'_>],
	symbol_count: usize,
) -> Result<Vec<Vec<Relocation>>, Unreadable> {
	let mut found = vec![Vec::new(); raw_list.len()];
	for raw in raw_list {
		let Some(holder) = raw_list
			.get(raw.info)
			.filter(|holder| raw.info != 0 && holder.section.is_allocated())
		else {
			continue;
		};
		if UNKNOWN_RELOCATION_KIND_LIST.contains(&raw.section.kind) {
			return Err(Unreadable::UnknownRelocation(raw.section.kind));
		}
		if raw.section.kind != RELOCATION_KIND {
			continue;
		}
		let (entry_list, []) = raw.section.content.as_chunks::<RELOCATION_SIZE>() else {
			return Err(Unreadable::Broken);
		};
		let list = found.get_mut(raw.info).ok_or(Unreadable::Broken)?;
		for entry in entry_list {
			let relocation = Relocation::read(entry)?;
			if relocation.symbol >= symbol_count || relocation.offset >= holder.section.size {
				return Err(Unreadable::Broken);
			}
			list.push(relocation);
		}
	}
	for list in &mut found {
		list.sort_by_key(|relocation: &Relocation| relocation.offset);
	}
	Ok(found)
}

pub(crate) fn section_table<'content>(
	content: &'content [u8],
	kind_list: &[u16],
) -> Result<SectionTable<'content>, Unreadable> {
	if !content.starts_with(MAGIC) {
		return Err(Unreadable::NotElf);
	}
	let header = content.get(..HEADER_SIZE).ok_or(Unreadable::Broken)?;
	if !header.starts_with(LITTLE_64_MAGIC) || u16_at(header, MACHINE_AT)? != MACHINE {
		return Err(Unreadable::OtherMachine);
	}
	let table = content
		.get(size(u64_at(header, SECTION_TABLE_AT)?)?..)
		.ok_or(Unreadable::Broken)?
		.as_chunks::<SECTION_ENTRY_SIZE>()
		.0;
	let first = table.first().ok_or(Unreadable::Broken)?;
	if !kind_list.contains(&u16_at(header, KIND_AT)?)
		|| usize::from(u16_at(header, SECTION_ENTRY_SIZE_AT)?) != SECTION_ENTRY_SIZE
	{
		return Err(Unreadable::Broken);
	}
	let count = match u16_at(header, SECTION_COUNT_AT)? {
		0 => size(u64_at(first, 0x20)?)?,
		short => usize::from(short),
	};
	let name_table = match u16_at(header, NAME_TABLE_AT)? {
		EXTENDED_INDEX => index(u32_at(first, 0x28)?),
		short => usize::from(short),
	};
	Ok(SectionTable {
		entry_list: table.get(..count).ok_or(Unreadable::Broken)?,
		name_table,
	})
}
