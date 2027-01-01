use crate::test_support::{ObjectFile, SectionDraft};

const CODE_FLAG: u64 = 6;
const DATA_FLAG: u64 = 3;
const DYNAMIC_KIND: u32 = 6;
const DYNAMIC_SYMBOL_KIND: u32 = 11;
const NAME_TABLE_KIND: u32 = 3;
const PROGRAM_KIND: u32 = 1;
const START_KIND: u32 = 14;

fn dynamic_symbol(name: u32, section: u16, value: u64) -> Vec<u8> {
	[
		&name.to_le_bytes()[..],
		&[0x12, 0],
		&section.to_le_bytes(),
		&value.to_le_bytes(),
		&[0; 8],
	]
	.concat()
}

fn dynamic_symbol_table() -> SectionDraft {
	let content = [
		dynamic_symbol(0, 0, 0),
		dynamic_symbol(1, 0, 0x1010),
		dynamic_symbol(7, 1, 0x1000),
		dynamic_symbol(13, 0, 0),
	]
	.concat();
	SectionDraft {
		link: 5,
		..section(0x3100, ".dynsym", content, DATA_FLAG, DYNAMIC_SYMBOL_KIND)
	}
}

const fn section(
	address: u64,
	name: &'static str,
	content: Vec<u8>,
	flag: u64,
	kind: u32,
) -> SectionDraft {
	SectionDraft {
		address,
		align: 8,
		content,
		entry_size: 0,
		flag,
		kind,
		link: 0,
		name,
		relocation_list: Vec::new(),
	}
}

pub(crate) fn sample_program() -> ObjectFile {
	let pointer = |list: &[u64]| list.iter().flat_map(|at| at.to_le_bytes()).collect();
	ObjectFile {
		is_program: true,
		section_list: vec![
			section(0x1000, ".text", (0..32).collect(), CODE_FLAG, PROGRAM_KIND),
			section(
				0x2000,
				".init_array",
				pointer(&[0x1008, 0, 0x1000, u64::MAX]),
				DATA_FLAG,
				START_KIND,
			),
			section(
				0x3000,
				".dynamic",
				pointer(&[30, 8, 0, 0, 1, 8]),
				DATA_FLAG,
				DYNAMIC_KIND,
			),
			dynamic_symbol_table(),
			section(
				0x3200,
				".dynstr",
				b"\0moved\0shown\0asked\0".to_vec(),
				DATA_FLAG,
				NAME_TABLE_KIND,
			),
		],
		symbol_list: vec![
			("one.c", 4, 0xfff1, 0),
			("first", 2, 1, 0x1000),
			("", 4, 0xfff1, 0),
			("hidden", 2, 1, 0x1008),
			("puts@LIB_2", 0x12, 1, 0x1010),
			("absent", 0x12, 0, 0),
		],
	}
}
