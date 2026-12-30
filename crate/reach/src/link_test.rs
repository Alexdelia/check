use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};

use crate::test_support::{Row, table};
use crate::{Link, LinkInput, Undecided, expanded, program_reach};

const FILE_LIST: [&str; 7] = [
	"/s/case.o",
	"/s/libone.rlib",
	"/r/lib/rustlib/x/lib/libstd.rlib",
	"/n/libnative.a",
	"/n/libnative.so",
	"/n/exact.a",
	"/n/libssl.so.3",
];

fn argument_list(text: &str) -> Vec<OsString> {
	text.split_whitespace().map(OsString::from).collect()
}

fn link(text: &str) -> Link {
	Link::new(&argument_list(text), &|path| {
		FILE_LIST.iter().any(|file| path == Path::new(file))
	})
}

#[test]
fn inputs_are_told_apart_in_order() {
	let found = link(
		"-m64 /s/case.o /s/libone.rlib -L /n -Wl,-Bstatic -lnative -Wl,-Bdynamic -lnative \
		 -l:exact.a /n/libssl.so.3 -lc /r/lib/rustlib/x/lib/libstd.rlib -o /t/out",
	);

	assert_eq!(
		found.input_list,
		[
			LinkInput::Object(PathBuf::from(FILE_LIST[0])),
			LinkInput::Archive(PathBuf::from(FILE_LIST[1])),
			LinkInput::Archive(PathBuf::from(FILE_LIST[3])),
			LinkInput::Shared(PathBuf::from(FILE_LIST[4])),
			LinkInput::Archive(PathBuf::from(FILE_LIST[5])),
			LinkInput::Shared(PathBuf::from(FILE_LIST[6])),
			LinkInput::Toolchain(PathBuf::from(FILE_LIST[2])),
		]
	);
	assert_eq!(found.unfound_list, ["c"]);
	assert_eq!(found.output, Some(PathBuf::from("/t/out")));
	assert_eq!(
		found.argument_list,
		argument_list("-m64 -Bstatic -lnative -Bdynamic -lnative -l:exact.a -lc")
	);
}

#[test]
fn argument_that_exchanges_functions_is_named() {
	for (text, named) in [
		("-Wl,--defsym=a=b", "--defsym=a=b"),
		("-Wl,--wrap,malloc", "--wrap"),
		("-Xlinker -Tscript.ld", "-Tscript.ld"),
		("-flto=auto", "-flto=auto"),
		("-Wl,-plugin-opt=O2", "-plugin-opt=O2"),
	] {
		assert_eq!(
			program_reach(&link(text), &[], None),
			Err(Undecided::Rewired(named.to_owned())),
			"{text}"
		);
	}
	assert_eq!(
		program_reach(&link("-Wl,--gc-sections -rdynamic"), &[], None),
		Err(Undecided::NoStart)
	);
}

#[test]
fn response_file_is_opened_with_its_quotes() {
	let read = |path: &Path| match path.to_str() {
		Some("/list") => Ok(b"-one \"two words\" 'x y' a\\ b\n@/next".to_vec()),
		Some("/next") => Ok(b"last".to_vec()),
		Some("/ring") => Ok(b"@/ring".to_vec()),
		_ => Err(io::Error::from(io::ErrorKind::NotFound)),
	};

	assert_eq!(
		expanded(&argument_list("first @/list @gone"), &read).unwrap(),
		["first", "-one", "two words", "x y", "a b", "last", "@gone"]
	);
	drop(expanded(&argument_list("@/ring"), &read).unwrap_err());
}

#[test]
fn shared_library_and_list_of_names_count_by_content() {
	let table_list = [table(&[Row::new("main", "main", &[])])];
	let root = |name: &str, content: &str| {
		let mut found = link(&format!("/n/libssl.so.3 -Wl,--version-script={name}"));
		let file_list = [("/n/libssl.so.3", "library"), ("/t/list", content)];
		for (path, text) in file_list {
			let mut encoder = KeyEncoder::new("file", 1);
			encoder.push_text(text);
			let _: Option<Key> = found.library_map.insert(PathBuf::from(path), encoder.key());
		}
		program_reach(&found, &table_list, None).unwrap().root
	};

	assert_eq!(root("/t/list", "one"), root("/t/list", "one"));
	assert_ne!(root("/t/list", "one"), root("/t/list", "two"));
	assert_eq!(root("/a/names", "one"), root("/b/names", "two"));
	assert_eq!(
		program_reach(&link("/n/libssl.so.3"), &table_list, None)
			.unwrap_err()
			.to_string(),
		"the shared library `/n/libssl.so.3` was not read"
	);
}
