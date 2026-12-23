const HEADER_SIZE: usize = 0x40;
const LOADED_FLAG: u64 = 2;
const NAME_TABLE_KIND: u32 = 3;
const PROGRAM_KIND: u32 = 1;

pub(crate) struct ElfSection {
	pub content: Vec<u8>,
	pub flag: u64,
	pub kind: u32,
	pub name: String,
}

impl ElfSection {
	pub(crate) fn allocated(name: &str, content: &[u8]) -> Self {
		Self {
			content: content.to_vec(),
			flag: LOADED_FLAG,
			kind: PROGRAM_KIND,
			name: name.to_owned(),
		}
	}

	fn entry(&self, name_at: usize, offset: usize) -> Vec<u8> {
		let mut entry = vec![0; HEADER_SIZE];
		entry[..4].copy_from_slice(&u32::try_from(name_at).unwrap().to_le_bytes());
		entry[4..8].copy_from_slice(&self.kind.to_le_bytes());
		entry[8..16].copy_from_slice(&self.flag.to_le_bytes());
		entry[0x18..0x20].copy_from_slice(&wide(offset));
		entry[0x20..0x28].copy_from_slice(&wide(self.content.len()));
		entry
	}

	pub(crate) fn loose(name: &str, content: &[u8]) -> Self {
		Self {
			flag: 0,
			..Self::allocated(name, content)
		}
	}
}

pub(crate) fn elf_file(section_list: &[ElfSection]) -> Vec<u8> {
	let mut name_table = vec![0];
	let mut file = vec![0; HEADER_SIZE];
	let mut table = Vec::new();
	for section in section_list {
		table.extend(section.entry(name_table.len(), file.len()));
		name_table.extend(section.name.as_bytes());
		name_table.push(0);
		file.extend(&section.content);
	}
	let name_section = ElfSection {
		content: name_table,
		flag: 0,
		kind: NAME_TABLE_KIND,
		name: String::new(),
	};
	table.extend(name_section.entry(0, file.len()));
	file.extend(&name_section.content);
	let table_at = file.len();
	file[..6].copy_from_slice(b"\x7fELF\x02\x01");
	file[0x28..0x30].copy_from_slice(&wide(table_at));
	file[0x3a..0x3c].copy_from_slice(&0x40_u16.to_le_bytes());
	file[0x3c..0x3e].copy_from_slice(&short(section_list.len().saturating_add(1)));
	file[0x3e..0x40].copy_from_slice(&short(section_list.len()));
	file.extend(table);
	file
}

fn short(number: usize) -> [u8; 2] {
	u16::try_from(number).unwrap().to_le_bytes()
}

fn wide(number: usize) -> [u8; 8] {
	u64::try_from(number).unwrap().to_le_bytes()
}
