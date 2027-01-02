use crate::test_support::{ObjectFile, SectionDraft, archive_file, sample_object};
use crate::{AimTarget, Unreadable, archive_table, object_table, table_from_memo, table_memo};

const fn section(name: &'static str, content: Vec<u8>, flag: u64) -> SectionDraft {
	SectionDraft {
		address: 0,
		align: 8,
		content,
		entry_size: 0,
		flag,
		kind: 1,
		link: 0,
		name,
		relocation_list: Vec::new(),
	}
}

#[test]
fn members_are_joined_in_order() {
	let object = sample_object().bytes();
	let one = object_table(&object).unwrap();
	let file = archive_file(&[
		("/", b"index"),
		("lib.rmeta/", b"any"),
		("a.o/", &object),
		("b.o/", &object),
	]);
	let found = archive_table(&file).unwrap();

	assert_eq!(
		found.atom_list,
		[one.atom_list.clone(), one.atom_list].concat()
	);
	assert_eq!(found.name_list, one.name_list);
	assert_eq!(found.definition_list.len(), 2 * one.definition_list.len());
	assert_eq!(table_from_memo(&table_memo(&found)), Some(found));
}

#[test]
fn print_of_a_member_aims_at_data_of_this_member() {
	let object = ObjectFile {
		is_program: false,
		section_list: vec![
			SectionDraft {
				relocation_list: vec![(4, 2, 1, -4)],
				..section(".text.get", vec![1; 8], 6)
			},
			section(".rodata", vec![7; 8], 2),
		],
		symbol_list: vec![("own", 1, 2, 0), ("get", 0x12, 1, 0)],
	}
	.bytes();
	let count = u32::try_from(object_table(&object).unwrap().print_list.len()).unwrap();
	let found = archive_table(&archive_file(&[("a.o/", &object), ("b.o/", &object)])).unwrap();
	let aimed_list: Vec<AimTarget> = found
		.print_list
		.iter()
		.flat_map(|print| &print.aim_list)
		.map(|aim| aim.target)
		.collect();

	let [AimTarget::Print(one), AimTarget::Print(two)] = aimed_list[..] else {
		panic!("{aimed_list:?}");
	};
	assert_eq!(two, one.strict_add(count));
}

#[test]
fn member_that_is_no_machine_code_is_refused() {
	let refused = |content: &[u8]| archive_table(&archive_file(&[("a.o/", content)])).unwrap_err();

	assert_eq!(refused(b"BC\xc0\xde...."), Unreadable::LinkTimeCode);
	assert_eq!(refused(b"\xde\xc0\x17\x0b"), Unreadable::LinkTimeCode);
	assert_eq!(refused(b"words"), Unreadable::NotElf);
	assert_eq!(archive_table(b"!<thin>\n"), Err(Unreadable::ThinArchive));
	assert_eq!(archive_table(b"\x7fELF"), Err(Unreadable::NotElf));
	assert_eq!(archive_table(b"!<arch>\nshort"), Err(Unreadable::Broken));
}
