use crate::Unreadable;
use crate::elf::RawSection;
use crate::number::{index, u16_at, u32_at, u64_at};
use crate::symbol::{Symbol, SymbolPlace};
use crate::text_table::TextTable;

const ABSOLUTE_INDEX: u16 = 0xfff1;
const BINDING_SHIFT: u32 = 4;
const COMMON_INDEX: u16 = 0xfff2;
pub(crate) const ENTRY_SIZE: usize = 24;
const EXTENDED_INDEX: u16 = 0xffff;
const EXTENDED_KIND: u32 = 18;
const HIDDEN_LIST: [u8; 2] = [1, 2];
const KIND_MASK: u8 = 0xf;
const LINK_TIME_CODE_NAME: &[u8] = b"__gnu_lto_slim";
const RESERVED_INDEX: u16 = 0xff00;
pub(crate) const SYMBOL_TABLE_KIND: u32 = 2;
const VERSION_MARK: u8 = b'@';
const VISIBILITY_MASK: u8 = 0x3;

pub(crate) fn has_symbol_table(raw_list: &[RawSection<'_>]) -> bool {
	raw_list
		.iter()
		.any(|raw| raw.section.kind == SYMBOL_TABLE_KIND)
}

pub(crate) fn symbol_list<'content>(
	raw_list: &[RawSection<'content>],
	text: &mut TextTable,
) -> Result<Vec<Symbol<'content>>, Unreadable> {
	let mut table_list = raw_list
		.iter()
		.enumerate()
		.filter(|(_, raw)| raw.section.kind == SYMBOL_TABLE_KIND);
	let Some((at, table)) = table_list.next() else {
		return Ok(Vec::new());
	};
	if table_list.next().is_some() {
		return Err(Unreadable::Broken);
	}
	let name_table = raw_list
		.get(table.link)
		.ok_or(Unreadable::Broken)?
		.section
		.content;
	let extended = raw_list
		.iter()
		.find(|raw| raw.section.kind == EXTENDED_KIND && raw.link == at)
		.map_or(&[][..], |raw| raw.section.content);
	let (entry_list, []) = table.section.content.as_chunks::<ENTRY_SIZE>() else {
		return Err(Unreadable::Broken);
	};
	entry_list
		.iter()
		.enumerate()
		.map(|(position, entry)| {
			let name = text.name(name_table, u32_at(entry, 0)?)?;
			if name == LINK_TIME_CODE_NAME {
				return Err(Unreadable::LinkTimeCode);
			}
			let [.., mark, other, _, _] = *entry.first_chunk::<8>().ok_or(Unreadable::Broken)?;
			let place = place(u16_at(entry, 6)?, extended, position, raw_list.len())?;
			Ok(Symbol {
				binding: mark >> BINDING_SHIFT,
				is_hidden: HIDDEN_LIST.contains(&(other & VISIBILITY_MASK)),
				kind: mark & KIND_MASK,
				name: if place == SymbolPlace::Undefined {
					name
				} else {
					without_version(name)
				},
				place,
				size: u64_at(entry, 16)?,
				value: u64_at(entry, 8)?,
			})
		})
		.collect()
}

fn place(
	short: u16,
	extended: &[u8],
	position: usize,
	section_count: usize,
) -> Result<SymbolPlace, Unreadable> {
	let section = match short {
		0 => return Ok(SymbolPlace::Undefined),
		ABSOLUTE_INDEX => return Ok(SymbolPlace::Absolute),
		COMMON_INDEX => return Ok(SymbolPlace::Common),
		EXTENDED_INDEX => index(u32_at(extended, position.saturating_mul(4))?),
		RESERVED_INDEX.. => return Err(Unreadable::Broken),
		_ => usize::from(short),
	};
	if section >= section_count {
		return Err(Unreadable::Broken);
	}
	Ok(SymbolPlace::Section(section))
}

fn without_version(name: &[u8]) -> &[u8] {
	name.iter()
		.position(|byte| *byte == VERSION_MARK)
		.filter(|at| *at > 0)
		.and_then(|at| name.get(..at))
		.unwrap_or(name)
}
