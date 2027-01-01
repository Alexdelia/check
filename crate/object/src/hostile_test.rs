use crate::test_support::{archive_file, sample_object, sample_program};
use crate::{
	Unreadable, archive_table, library_name, linked_program, object_table, table_from_memo,
	table_memo,
};

const LARGE_LIST: [u64; 6] = [
	u64::MAX,
	u64::MAX >> 1,
	1 << 63,
	0xffff_ffff,
	0x7fff_ffff,
	0x1_0000,
];

#[test]
fn file_cut_anywhere_is_read_without_a_panic() {
	let file = sample_object().bytes();
	for end in 0..file.len() {
		drop(archive_table(&archive_file(&[("a.o/", &file[..end])])));
		assert!(object_table(&file[..end]).is_err(), "cut at {end}");
	}
}

#[test]
fn any_changed_byte_is_read_without_a_panic() {
	let file = sample_object().bytes();
	for at in 0..file.len() {
		for value in [0, 1, 0x7f, 0x80, 0xff] {
			let mut changed = file.clone();
			changed[at] = value;
			drop(object_table(&changed));
		}
	}
}

#[test]
fn any_number_set_to_a_large_one_is_read_without_a_panic() {
	let file = sample_object().bytes();
	for at in (0..file.len() - 8).step_by(4) {
		for number in LARGE_LIST {
			let mut changed = file.clone();
			changed[at..at + 8].copy_from_slice(&number.to_le_bytes());
			drop(object_table(&changed));
			changed[at + 4..at + 8].copy_from_slice(&file[at + 4..at + 8]);
			drop(object_table(&changed));
		}
	}
}

#[test]
fn damaged_program_is_read_without_a_panic() {
	let file = sample_program().bytes();
	for end in 0..file.len() {
		assert!(linked_program(&file[..end]).is_err(), "cut at {end}");
	}
	for at in 0..file.len() {
		for value in [0, 1, 0x7f, 0x80, 0xff] {
			let mut changed = file.clone();
			changed[at] = value;
			drop(linked_program(&changed));
			assert!(library_name(&changed).is_none_or(|name| name.len() < file.len()));
		}
	}
	for at in (0..file.len() - 8).step_by(4) {
		for number in LARGE_LIST {
			let mut changed = file.clone();
			changed[at..at + 8].copy_from_slice(&number.to_le_bytes());
			drop(linked_program(&changed));
			assert!(library_name(&changed).is_none_or(|name| name.len() < file.len()));
		}
	}
}

#[test]
fn damaged_memo_is_no_table() {
	let memo = table_memo(&object_table(&sample_object().bytes()).unwrap());
	for at in 0..memo.len() {
		let mut changed = memo.clone();
		changed[at] ^= 1;
		assert_eq!(table_from_memo(&changed), None, "byte {at}");
		assert_eq!(table_from_memo(&memo[..at]), None, "cut at {at}");
	}
}

#[test]
fn sections_that_share_their_bytes_are_refused() {
	let mut file = sample_object().bytes();
	let table_at =
		usize::try_from(u64::from_le_bytes(file[0x28..0x30].try_into().unwrap())).unwrap();
	let size = u64::try_from(file.len()).unwrap().to_le_bytes();
	for section in [1, 2] {
		let entry = &mut file[table_at.strict_add(0x40_usize.strict_mul(section))..];
		entry[0x18..0x28].copy_from_slice(&[[0; 8], size].concat());
	}

	assert_eq!(object_table(&file), Err(Unreadable::Broken));
}
