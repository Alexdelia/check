use std::ffi::OsString;
use std::iter;
use std::path::PathBuf;

use object::LinkedProgram;

use crate::test_support::{Row, program, table};
use crate::{Link, LinkInput, Undecided, program_reach};

const CALLER: Row = Row::new("main", "main", &[]);
const MAIN: Row = Row::new("main", "main", &["value", "__umodti3", "__start_items"]);

fn told(
	library: &str,
	needed_list: &[&'static str],
	held_list: &[&'static str],
	exported_list: &[&'static str],
) -> Result<(), Undecided> {
	let held: Vec<(&str, &str)> = iter::once(("main", "main"))
		.chain(held_list.iter().map(|name| (*name, "other")))
		.collect();
	let program = LinkedProgram {
		exported_list: exported_list.iter().map(|name| name.as_bytes()).collect(),
		needed_list: needed_list.iter().map(|name| name.as_bytes()).collect(),
		..program(&held)
	};
	let argument_list: Vec<OsString> = library.split(' ').map(OsString::from).collect();
	let link = Link::new(&argument_list, &|_| false);
	program_reach(&link, &program, &[table(&[MAIN])], None).map(drop)
}

#[test]
fn library_without_a_file_is_undecided_only_when_the_program_took_from_it() {
	let unread = |name: &str| Err(Undecided::UnknownFile(name.to_owned()));

	assert_eq!(told("-lv", &[], &["value"], &[]), unread("-lv"));
	assert_eq!(told("-lv", &[], &[], &["who"]), unread("-lv"));
	assert_eq!(told("-lc", &[], &["value"], &["who"]), Ok(()));
	assert_eq!(told("-lv", &[], &[], &["main"]), Ok(()));
	assert_eq!(told("-lv", &[], &["who"], &[]), Ok(()));
	for name in ["__umodti3", "__start_items"] {
		assert_eq!(told("-lv", &[], &[name], &[]), unread("-lv"), "{name}");
	}
	assert_eq!(
		told("-Wl,-Bstatic -lv", &[], &["value"], &[]),
		unread("-l:libv.a")
	);
}

#[test]
fn name_that_nobody_asks_for_counts_beside_a_shared_c_library() {
	let with = |library| told(library, &["libc.so.6"], &["who"], &[]);

	assert_eq!(with("-lv"), Err(Undecided::UnknownFile("-lv".to_owned())));
	assert_eq!(with("-lc"), Ok(()));
}

#[test]
fn program_without_names_does_not_tell_what_a_library_gave() {
	let stripped = |library: &str| {
		let program = LinkedProgram {
			has_name_table: false,
			..LinkedProgram::default()
		};
		let link = Link::new(&[OsString::from(library)], &|_| false);
		program_reach(&link, &program, &[table(&[CALLER])], None).map(drop)
	};

	assert_eq!(
		stripped("-lv"),
		Err(Undecided::UnknownFile("-lv".to_owned()))
	);
	assert_eq!(stripped("-lc"), Ok(()));
}

#[test]
fn library_the_program_needs_is_undecided_when_it_was_not_read() {
	let with = |library, needed| told(library, &[needed], &[], &[]);

	for (library, needed) in [
		("-lv", "libv.so"),
		("-lv", "/own/folder/libv.so.1"),
		("-l:libv.so.1", "libv.so.1"),
		("-lv", "libvalue.so"),
		("-lutil", "libutil.so"),
		("-lstdc++", "libstdc++.so"),
	] {
		assert_eq!(
			with(library, needed),
			Err(Undecided::UnknownFile(needed.to_owned()))
		);
	}
	assert_eq!(with("-lstdc++", "libstdc++.so.6"), Ok(()));
	assert_eq!(with("-Wl,-Bstatic -lgcc_eh", "libc.so.6"), Ok(()));
}

#[test]
fn library_that_was_read_is_known_by_its_name_alone() {
	let with = |needed: &'static str, file: &str| {
		let link = Link {
			input_list: vec![LinkInput::Toolchain(PathBuf::from(
				"/r/lib/rustlib/x/lib/libstd-1.so",
			))],
			library_name_set: iter::once(OsString::from(file)).collect(),
			..Link::default()
		};
		let program = LinkedProgram {
			needed_list: vec![needed.as_bytes()],
			..program(&[("main", "main")])
		};
		program_reach(&link, &program, &[table(&[MAIN])], None).map(drop)
	};

	assert_eq!(with("libv.so.1", "libv.so.1"), Ok(()));
	assert_eq!(with("/own/folder/libv.so", "libv.so"), Ok(()));
	assert_eq!(with("libstd-1.so", "libv.so"), Ok(()));
	assert_eq!(
		with("libv.so.2", "libv.so.1"),
		Err(Undecided::UnknownFile("libv.so.2".to_owned()))
	);
}
