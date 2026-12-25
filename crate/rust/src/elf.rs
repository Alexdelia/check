use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::unix::fs::FileExt as _;

const ALLOCATED_FLAG: u64 = 2;
const HEADER_SIZE: usize = 0x40;
const LITTLE_64_MAGIC: &[u8] = b"\x7fELF\x02\x01";
const NAME_ENTRY_INDEX_AT: usize = 0x3e;
const NO_BYTE_KIND: u32 = 8;
const SECTION_COUNT_AT: usize = 0x3c;
const SECTION_ENTRY_SIZE: usize = 0x40;
const SECTION_ENTRY_SIZE_AT: usize = 0x3a;
const SECTION_TABLE_AT: usize = 0x28;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Section {
	pub flag_set: u64,
	pub kind: u32,
	pub name: Vec<u8>,
	pub offset: u64,
	pub size: u64,
}

impl Section {
	pub(crate) const fn is_allocated(&self) -> bool {
		self.flag_set & ALLOCATED_FLAG != 0
	}

	pub(crate) fn read(&self, file: &File) -> io::Result<Vec<u8>> {
		if self.kind == NO_BYTE_KIND {
			return Ok(Vec::new());
		}
		read_at(file, self.offset, self.size)
	}

	pub(crate) const fn size(&self) -> u64 {
		self.size
	}
}

pub(crate) fn section_list(file: &File) -> io::Result<Option<Vec<Section>>> {
	match parsed_section_list(file) {
		Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
		other => other,
	}
}

fn field<const SIZE: usize>(byte_list: &[u8], at: usize) -> Option<[u8; SIZE]> {
	byte_list.get(at..)?.first_chunk().copied()
}

fn name_of(name_table: &[u8], at: u32) -> Option<Vec<u8>> {
	name_table
		.get(usize::try_from(at).ok()?..)?
		.split(|byte| *byte == 0)
		.next()
		.map(<[u8]>::to_vec)
}

fn parsed_section_list(file: &File) -> io::Result<Option<Vec<Section>>> {
	let header = read_at(file, 0, wide(HEADER_SIZE))?;
	let Some((table_at, table_size, name_index)) = table_place(&header) else {
		return Ok(None);
	};
	let table = read_at(file, table_at, wide(table_size))?;
	let raw_list: Option<Vec<(u32, Section)>> = table
		.as_chunks::<SECTION_ENTRY_SIZE>()
		.0
		.iter()
		.map(|entry| raw_section(entry))
		.collect();
	let Some((section_list, name_section)) = raw_list.and_then(|read_list| {
		let name_section = read_list.get(name_index)?.1.clone();
		Some((read_list, name_section))
	}) else {
		return Ok(None);
	};
	let name_table = name_section.read(file)?;
	Ok(section_list
		.into_iter()
		.map(|(name_at, section)| {
			Some(Section {
				name: name_of(&name_table, name_at)?,
				..section
			})
		})
		.collect())
}

fn raw_section(entry: &[u8]) -> Option<(u32, Section)> {
	Some((
		u32::from_le_bytes(field(entry, 0)?),
		Section {
			flag_set: u64::from_le_bytes(field(entry, 0x08)?),
			kind: u32::from_le_bytes(field(entry, 0x04)?),
			name: Vec::new(),
			offset: u64::from_le_bytes(field(entry, 0x18)?),
			size: u64::from_le_bytes(field(entry, 0x20)?),
		},
	))
}

fn read_at(file: &File, at: u64, size: u64) -> io::Result<Vec<u8>> {
	let end = at.checked_add(size).ok_or(ErrorKind::UnexpectedEof)?;
	if end > file.metadata()?.len() {
		return Err(ErrorKind::UnexpectedEof.into());
	}
	let mut byte_list = vec![0; usize::try_from(size).map_err(io::Error::other)?];
	file.read_exact_at(&mut byte_list, at)?;
	Ok(byte_list)
}

fn table_place(header: &[u8]) -> Option<(u64, usize, usize)> {
	if !header.starts_with(LITTLE_64_MAGIC) {
		return None;
	}
	let entry_size = usize::from(u16::from_le_bytes(field(header, SECTION_ENTRY_SIZE_AT)?));
	let count = usize::from(u16::from_le_bytes(field(header, SECTION_COUNT_AT)?));
	if count == 0 || entry_size != SECTION_ENTRY_SIZE {
		return None;
	}
	Some((
		u64::from_le_bytes(field(header, SECTION_TABLE_AT)?),
		count.checked_mul(entry_size)?,
		usize::from(u16::from_le_bytes(field(header, NAME_ENTRY_INDEX_AT)?)),
	))
}

fn wide(size: usize) -> u64 {
	u64::try_from(size).unwrap_or(u64::MAX)
}
