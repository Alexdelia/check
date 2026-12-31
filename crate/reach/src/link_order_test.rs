use std::ffi::OsString;
use std::io;
use std::path::Path;

use once::Key;

use crate::test_support::{Row, table};
use crate::{Link, Undecided, program_reach};

const FILE_LIST: [(&str, &str); 8] = [
	("/n/libssl.so.3", "\x7fELF library"),
	("/n/libplain.so.1", "\x7fELF plain"),
	("/n/real.a", "archive"),
	("/n/libother.so", "\x7fELF other"),
	(
		"/n/libscript.so",
		"/* GNU ld script ( */\nOUTPUT_FORMAT(elf64-x86-64)\nGROUP ( /n/real.a libplain.so.1 AS_NEEDED ( -lother ) )",
	),
	("/n/liblost.so", "INPUT(-lgone)"),
	("/t/list", "one"),
	("/n/libring.so", "INPUT(libring.so)"),
];

fn reached(text: &str, change: Option<(&str, &str)>) -> Result<Key, Undecided> {
	let argument_list: Vec<OsString> = text.split_whitespace().map(OsString::from).collect();
	let mut link = Link::new(&argument_list, &|path| {
		!path.starts_with("/gone") && path.extension().is_some()
	});
	link.read_content(&|path: &Path| {
		change
			.iter()
			.chain(&FILE_LIST)
			.find(|(file, _)| path == Path::new(file))
			.map(|(_, content)| content.as_bytes().to_vec())
			.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
	});
	program_reach(&link, &[table(&[Row::new("main", "main", &[])])], None).map(|found| found.root)
}

fn root(text: &str) -> Key {
	reached(text, None).unwrap()
}

#[test]
fn place_of_an_option_between_the_inputs_counts() {
	for (before, after) in [
		(
			"/n/one.a -Wl,--whole-archive /n/two.a",
			"-Wl,--whole-archive /n/one.a /n/two.a",
		),
		(
			"/n/x.a -Wl,--whole-archive /n/a.a -Wl,--no-whole-archive /n/b.a",
			"/n/x.a -Wl,--whole-archive /n/b.a -Wl,--no-whole-archive /n/a.a",
		),
		("/n/one.a /n/libssl.so.3", "/n/libssl.so.3 /n/one.a"),
		(
			"/n/one-1.rlib /n/libssl.so.3 /n/two-1.rlib",
			"/n/two-1.rlib /n/libssl.so.3 /n/one-1.rlib",
		),
		(
			"/r/lib/rustlib/x/lib/libstd-1.rlib",
			"/r/lib/rustlib/x/lib/libstd-2.rlib",
		),
	] {
		assert_ne!(root(before), root(after), "{before}");
	}
}

#[test]
fn number_of_objects_and_of_crates_does_not_count() {
	let before = root("/t/a.o /t/b.o -Wl,-Bstatic /n/libone-1.rlib -Wl,-Bdynamic -lc");

	for text in [
		"/t/a.o -Wl,-Bstatic /n/libone-1.rlib -Wl,-Bdynamic -lc",
		"/t/a.o /t/b.o /t/c.o -Wl,-Bstatic /n/libone-2.rlib /n/libtwo-1.rlib -Wl,-Bdynamic -lc",
	] {
		assert_eq!(root(text), before, "{text}");
	}
	assert_eq!(
		root("/n/one-1.rlib -Wl,-Bstatic /n/two-1.rlib"),
		root("/n/one-1.rlib -Wl,-Bstatic /n/other-1.rlib")
	);
	assert_eq!(
		root("/n/one-1.rlib /n/libssl.so.3 /n/two-1.rlib"),
		root("/n/one-2.rlib /n/libssl.so.3 /n/two-1.rlib")
	);
}

#[test]
fn shared_library_and_list_of_names_count_by_content() {
	let text = "/n/libssl.so.3 -Wl,--version-script=/t/list";
	for (file, content) in [("/n/libssl.so.3", "\x7fELF new"), ("/t/list", "two")] {
		assert_ne!(reached(text, Some((file, content))).unwrap(), root(text));
	}
	for (argument, path) in [
		("/n/unread.so.3", "/n/unread.so.3"),
		("-Wl,--version-script=/gone/list", "/gone/list"),
		("-Wl,--dynamic-list=/gone/names", "/gone/names"),
		("-Wl,-export-dynamic-symbol-list=/gone/names", "/gone/names"),
		("/n/liblost.so", "/n/libgone.so"),
	] {
		assert_eq!(
			reached(argument, None).unwrap_err().to_string(),
			format!("the linked file `{path}` was not read")
		);
	}
}

#[test]
fn library_that_is_a_linker_script_counts_with_all_it_names() {
	let text = "/n/libscript.so";
	for (file, content) in [
		("/n/real.a", "new"),
		("/n/libplain.so.1", "\x7fELF new"),
		("/n/libother.so", "\x7fELF new"),
	] {
		assert_ne!(
			reached(text, Some((file, content))).unwrap(),
			root(text),
			"{file}"
		);
	}
	assert_eq!(root(text), root(text));
	assert_eq!(root("/n/libring.so"), root("/n/libring.so"));
}
