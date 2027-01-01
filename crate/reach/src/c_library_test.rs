use object::LinkedProgram;
use once::Key;

use crate::test_support::{Row, program, table};
use crate::{Link, program_reach};

const MAIN: Row = Row::new("main", "main", &[]);

fn root(needed_list: &[&'static str]) -> Key {
	let program = LinkedProgram {
		needed_list: needed_list.iter().map(|name| name.as_bytes()).collect(),
		..program(&[("main", "main")])
	};
	program_reach(&Link::default(), &program, &[table(&[MAIN])], None)
		.unwrap()
		.root
}

#[test]
fn library_counts_with_its_place_and_parts_of_the_c_library_do_not_alone() {
	let before = root(&["libc.so.6"]);

	assert_eq!(root(&["libgcc_s.so.1", "libm.so.6", "libc.so.6"]), before);
	assert_eq!(root(&["libc.musl-x86_64.so.1"]), before);
	assert_ne!(root(&["libs.so", "libc.so.6"]), before);
	assert_ne!(root(&["libmine.so.6"]), before);
	assert_ne!(
		root(&["libs.so", "libt.so", "libc.so.6"]),
		root(&["libt.so", "libs.so", "libc.so.6"])
	);
	assert_ne!(
		root(&["libs.so", "libm.so.6", "libc.so.6"]),
		root(&["libs.so", "libc.so.6"])
	);
}

#[test]
fn folder_where_a_library_is_found_counts() {
	let with = |folder: &'static [u8]| {
		let program = LinkedProgram {
			folder_list: vec![folder],
			..program(&[("main", "main")])
		};
		program_reach(&Link::default(), &program, &[table(&[MAIN])], None)
			.unwrap()
			.root
	};

	assert_ne!(with(b"/one"), with(b"/two"));
}
