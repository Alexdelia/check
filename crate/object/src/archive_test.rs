use crate::test_support::{archive_file, sample_object};
use crate::{Unreadable, archive_table, object_table, table_from_memo, table_memo};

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
fn member_that_is_no_machine_code_is_refused() {
	let refused = |content: &[u8]| archive_table(&archive_file(&[("a.o/", content)])).unwrap_err();

	assert_eq!(refused(b"BC\xc0\xde...."), Unreadable::LinkTimeCode);
	assert_eq!(refused(b"\xde\xc0\x17\x0b"), Unreadable::LinkTimeCode);
	assert_eq!(refused(b"words"), Unreadable::NotElf);
	assert_eq!(archive_table(b"!<thin>\n"), Err(Unreadable::ThinArchive));
	assert_eq!(archive_table(b"\x7fELF"), Err(Unreadable::NotElf));
	assert_eq!(archive_table(b"!<arch>\nshort"), Err(Unreadable::Broken));
}
