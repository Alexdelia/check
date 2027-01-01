use crate::test_support::{ObjectFile, SectionDraft};

const CODE_FLAG: u64 = 6;
const DATA_FLAG: u64 = 2;
const PROGRAM_KIND: u32 = 1;
const STRING_FLAG: u64 = 0x32;

pub(crate) fn sample_object() -> ObjectFile {
	let section = |name, content: &[u8], flag, relocation_list: &[_]| SectionDraft {
		address: 0,
		align: 1,
		content: content.to_vec(),
		entry_size: u64::from(flag == STRING_FLAG),
		flag,
		kind: PROGRAM_KIND,
		link: 0,
		name,
		relocation_list: relocation_list.to_vec(),
	};
	let caller = [(1, 4, 6, -4), (8, 1, 3, 5)];
	let mut unwind = vec![12, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
	unwind.extend([12, 0, 0, 0, 20, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0]);
	ObjectFile {
		is_program: false,
		section_list: vec![
			section(".text.caller", &[0xe8; 16], CODE_FLAG, &caller),
			section(".text.inner", &[0x90; 8], CODE_FLAG, &[]),
			section(".rodata.str", b"good\0text\0", STRING_FLAG, &[]),
			section(".data.rel.ro", &[0; 8], DATA_FLAG, &[(0, 1, 2, 0)]),
			section(".eh_frame", &unwind, DATA_FLAG, &[(24, 2, 1, 0)]),
		],
		symbol_list: vec![
			("", 3, 1, 0),
			("", 3, 2, 0),
			("", 3, 3, 0),
			("caller", 0x12, 1, 0),
			("table", 0x11, 4, 0),
			("missing", 0x10, 0, 0),
		],
	}
}
