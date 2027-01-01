use crate::dynamic::dynamic;
use crate::elf::{PROGRAM_KIND_LIST, raw_section_list, section_table};
use crate::text_table::TextTable;

#[must_use]
pub fn library_name(content: &[u8]) -> Option<&[u8]> {
	let table = section_table(content, &PROGRAM_KIND_LIST).ok()?;
	let raw_list = raw_section_list(content, table.entry_list).ok()?;
	let mut text = TextTable::new(content.len());
	dynamic(&raw_list, &mut text).ok()?.own_name
}
