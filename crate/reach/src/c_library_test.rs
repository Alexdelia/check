use std::ffi::OsString;

use object::LinkedProgram;
use once::Key;

use crate::test_support::{Row, program, table};
use crate::{Link, program_reach};

const MAIN: Row = Row::new("main", "main", &[]);

fn root(needed_list: &[&'static str]) -> Key {
	let link = Link {
		library_name_set: needed_list.iter().map(OsString::from).collect(),
		..Link::default()
	};
	let program = LinkedProgram {
		needed_list: needed_list.iter().map(|name| name.as_bytes()).collect(),
		..program(&[("main", "main")])
	};
	program_reach(&link, &program, &[table(&[MAIN])], None)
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
	for own in ["libutil.so", "librt.so", "librt.so.2"] {
		assert_ne!(root(&[own, "libc.so.6"]), before, "{own}");
	}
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

#[test]
fn part_of_the_c_library_counts_when_an_input_looks_names_up() {
	let is_changed = |target_list| {
		let table_list = [table(&[Row {
			target_list,
			..MAIN
		}])];
		let root = |needed_list: &[&'static str]| {
			let program = LinkedProgram {
				needed_list: needed_list.iter().map(|name| name.as_bytes()).collect(),
				..program(&[("main", "main")])
			};
			program_reach(&Link::default(), &program, &table_list, None)
				.unwrap()
				.root
		};
		root(&["libm.so.6", "libc.so.6"]) != root(&["libc.so.6"])
	};

	assert!(!is_changed(&["puts"]));
	assert!(is_changed(&["dlopen"]));
	assert!(is_changed(&["dlsym"]));
	assert!(is_changed(&["dlvsym"]));
	assert!(is_changed(&["dl_iterate_phdr"]));
}
