use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt as _;

use crate::Unreadable;
use crate::elf::{
	HEADER_SIZE, PROGRAM_KIND_LIST, SECTION_TABLE_AT, place_of, raw_section_list, section_table,
};
use crate::number::{size, u64_at};
use crate::symbol_table::SYMBOL_TABLE_KIND;

const NAME_TABLE_KIND: u32 = 3;

pub fn program_content(file: &File) -> io::Result<Vec<u8>> {
	let whole = usize::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
	let mut content = vec![0; whole];
	let read = |buffer: &mut [u8], start: usize, end: usize| {
		let at = u64::try_from(start).map_err(io::Error::other)?;
		buffer
			.get_mut(start..end)
			.map_or(Ok(()), |part| file.read_exact_at(part, at))
	};
	read(&mut content, 0, HEADER_SIZE.min(whole))?;
	let table_at = u64_at(&content, SECTION_TABLE_AT).and_then(size);
	read(&mut content, table_at.unwrap_or(0).min(whole), whole)?;
	match wanted_list(&content) {
		Ok(place_list) => {
			for (start, end) in place_list {
				read(&mut content, start, end)?;
			}
		}
		Err(_unreadable) => read(&mut content, 0, whole)?,
	}
	Ok(content)
}

fn wanted_list(content: &[u8]) -> Result<Vec<(usize, usize)>, Unreadable> {
	let table = section_table(content, &PROGRAM_KIND_LIST)?;
	raw_section_list(content, table.entry_list)?
		.iter()
		.zip(table.entry_list)
		.filter(|(raw, _)| {
			raw.section.is_allocated()
				|| [NAME_TABLE_KIND, SYMBOL_TABLE_KIND].contains(&raw.section.kind)
		})
		.filter(|(raw, _)| !raw.section.content.is_empty())
		.map(|(_, entry)| place_of(entry))
		.collect()
}
