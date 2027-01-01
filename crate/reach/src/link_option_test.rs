use std::ffi::OsString;
use std::io;
use std::path::Path;

use once::Key;

use crate::test_support::{Row, program, table};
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
	program_reach(
		&link,
		&program(&[("main", "main")]),
		&[table(&[Row::new("main", "main", &[])])],
		None,
	)
	.map(|found| found.root)
}

#[test]
fn library_is_known_by_the_name_of_its_file_when_it_tells_none() {
	let mut link = Link::new(&[OsString::from("/n/libscript.so")], &|_| true);
	link.read_content(&|path: &Path| {
		FILE_LIST
			.iter()
			.find(|(file, _)| path == Path::new(file))
			.map(|(_, content)| content.as_bytes().to_vec())
			.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
	});
	let name_list: Vec<&OsString> = link.library_name_set.iter().collect();

	assert_eq!(name_list, ["libother.so", "libplain.so.1"]);
}

fn root(text: &str) -> Key {
	reached(text, None).unwrap()
}

#[test]
fn option_counts_and_the_choice_of_inputs_is_left_to_the_program() {
	let before = root("-m64 /t/a.o -Wl,-Bstatic /n/libone-1.rlib -Wl,-Bdynamic -lc");

	for text in [
		"-m64 /t/a.o /t/b.o -Wl,-Bstatic /n/libone-2.rlib /n/libtwo-1.rlib -Wl,-Bdynamic -lc",
		"-m64 /n/libtwo.a /t/a.o -Wl,--as-needed -lm -Wl,--push-state,--whole-archive /n/one.a -Wl,--pop-state",
		"-m64 -Wl,--start-group /n/one.a -Wl,--end-group /r/lib/rustlib/x/lib/libstd-1.rlib",
	] {
		assert_eq!(root(text), before, "{text}");
	}
	for text in ["/t/a.o", "-m64 -rdynamic /t/a.o", "-m64 -Wl,-z,now /t/a.o"] {
		assert_ne!(root(text), before, "{text}");
	}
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
