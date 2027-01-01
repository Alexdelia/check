const HEADER_SIZE: usize = 0x40;
const NAME_TABLE_KIND: u32 = 3;
const RELOCATION_KIND: u32 = 4;
const SYMBOL_TABLE_KIND: u32 = 2;

#[derive(Clone, Default)]
pub(crate) struct SectionDraft {
	pub address: u64,
	pub align: u64,
	pub content: Vec<u8>,
	pub entry_size: u64,
	pub flag: u64,
	pub kind: u32,
	pub link: u32,
	pub name: &'static str,
	pub relocation_list: Vec<(u64, u32, u32, i64)>,
}

#[derive(Clone, Default)]
pub(crate) struct ObjectFile {
	pub is_program: bool,
	pub section_list: Vec<SectionDraft>,
	pub symbol_list: Vec<(&'static str, u8, u16, u64)>,
}

struct Writer {
	file: Vec<u8>,
	name_table: Vec<u8>,
	table: Vec<u8>,
}

impl ObjectFile {
	pub(crate) fn bytes(&self) -> Vec<u8> {
		let mut writer = Writer {
			file: vec![0; HEADER_SIZE],
			name_table: vec![0],
			table: vec![0; HEADER_SIZE],
		};
		for section in &self.section_list {
			writer.add(section, [section.link, 0]);
		}
		let symbol_at = u32::try_from(self.section_list.len())
			.unwrap()
			.saturating_add(1);
		let (symbol_table, text) = self.symbol_table();
		writer.add(
			&SectionDraft {
				content: symbol_table,
				kind: SYMBOL_TABLE_KIND,
				..SectionDraft::default()
			},
			[symbol_at.saturating_add(1), 0],
		);
		writer.add(&text_table(text), [0, 0]);
		for (at, section) in (1..).zip(&self.section_list) {
			if !section.relocation_list.is_empty() {
				let mut table = relocation_table(section);
				table.flag = u64::from(self.is_program).strict_mul(2);
				writer.add(&table, [symbol_at, at]);
			}
		}
		writer.end(if self.is_program { 2 } else { 1 })
	}

	fn symbol_table(&self) -> (Vec<u8>, Vec<u8>) {
		let mut table = vec![0; 24];
		let mut text = vec![0];
		for (name, mark, section, value) in &self.symbol_list {
			let name_at = if name.is_empty() { 0 } else { text.len() };
			table.extend(u32::try_from(name_at).unwrap().to_le_bytes());
			table.extend([*mark, 0]);
			table.extend(section.to_le_bytes());
			table.extend(value.to_le_bytes());
			table.extend(0_u64.to_le_bytes());
			text.extend(name.as_bytes());
			text.push(0);
		}
		(table, text)
	}
}

impl Writer {
	fn add(&mut self, section: &SectionDraft, [link, info]: [u32; 2]) {
		self.table
			.extend(u32::try_from(self.name_table.len()).unwrap().to_le_bytes());
		self.table.extend(section.kind.to_le_bytes());
		self.table.extend(section.flag.to_le_bytes());
		self.table.extend(section.address.to_le_bytes());
		self.table.extend(wide(self.file.len()));
		self.table.extend(wide(section.content.len()));
		self.table.extend(link.to_le_bytes());
		self.table.extend(info.to_le_bytes());
		self.table.extend(section.align.to_le_bytes());
		self.table.extend(section.entry_size.to_le_bytes());
		self.name_table.extend(section.name.as_bytes());
		self.name_table.push(0);
		self.file.extend(&section.content);
	}

	fn end(mut self, kind: u8) -> Vec<u8> {
		let count = u16::try_from(self.table.len().strict_div(HEADER_SIZE)).unwrap();
		self.add(&text_table(self.name_table.clone()), [0, 0]);
		let table_at = self.file.len();
		self.file[..6].copy_from_slice(b"\x7fELF\x02\x01");
		self.file[0x10..0x14].copy_from_slice(&[kind, 0, 0x3e, 0]);
		self.file[0x28..0x30].copy_from_slice(&wide(table_at));
		self.file[0x3a..0x3c].copy_from_slice(&0x40_u16.to_le_bytes());
		self.file[0x3c..0x3e].copy_from_slice(&count.saturating_add(1).to_le_bytes());
		self.file[0x3e..0x40].copy_from_slice(&count.to_le_bytes());
		self.file.extend(self.table);
		self.file
	}
}

fn relocation_table(section: &SectionDraft) -> SectionDraft {
	let mut content = Vec::new();
	for (offset, kind, symbol, addend) in &section.relocation_list {
		content.extend(offset.to_le_bytes());
		content.extend(kind.to_le_bytes());
		content.extend(symbol.to_le_bytes());
		content.extend(addend.to_le_bytes());
	}
	SectionDraft {
		content,
		kind: RELOCATION_KIND,
		..SectionDraft::default()
	}
}

fn text_table(content: Vec<u8>) -> SectionDraft {
	SectionDraft {
		content,
		kind: NAME_TABLE_KIND,
		..SectionDraft::default()
	}
}

fn wide(number: usize) -> [u8; 8] {
	u64::try_from(number).unwrap().to_le_bytes()
}
