use crate::test_support::{ObjectFile, SectionDraft};

const CODE_FLAG: u64 = 6;
const DATA_FLAG: u64 = 3;
const DYNAMIC_KIND: u32 = 6;
const PROGRAM_KIND: u32 = 1;
const START_KIND: u32 = 14;

pub(crate) fn sample_program() -> ObjectFile {
	let pointer = |list: &[u64]| list.iter().flat_map(|at| at.to_le_bytes()).collect();
	let section = |address, name, content: Vec<u8>, flag, kind| SectionDraft {
		address,
		align: 8,
		content,
		flag,
		kind,
		name,
		..SectionDraft::default()
	};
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
