use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::test_support::program;
use crate::{Link, LinkInput, Undecided, expanded, program_reach};

const FILE_LIST: [&str; 9] = [
	"/s/case.o",
	"/s/libone.rlib",
	"/r/lib/rustlib/x/lib/libstd.rlib",
	"/n/libnative.a",
	"/n/libnative.so",
	"/n/exact.a",
	"/n/libssl.so.3",
	"/t/list",
	"/t/ld.so",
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
	assert_eq!(found.output, Some(PathBuf::from("/t/out")));
	assert_eq!(found.unfound_list, ["c"]);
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
		("-Wl,@/t/list", "@/t/list"),
		("-Wl,--remap-inputs=a.o=b.o", "--remap-inputs=a.o=b.o"),
		("-specs=/t/list", "-specs=/t/list"),
		(
			"-Wl,--retain-symbols-file=/t/list",
			"--retain-symbols-file=/t/list",
		),
		("-Wl,-x", "-x"),
		("-Wl,--discard-all", "--discard-all"),
		("-Wl,--start-lib", "--start-lib"),
		("-Wl,--just-symbols=/t/list", "--just-symbols=/t/list"),
	] {
		assert_eq!(
			program_reach(&link(text), &program(&[]), &[], None),
			Err(Undecided::Rewired(named.to_owned())),
			"{text}"
		);
	}
	assert_eq!(
		program_reach(
			&link("-Wl,--gc-sections -rdynamic"),
			&program(&[]),
			&[],
			None
		),
		Err(Undecided::NoStart)
	);
}

#[test]
fn response_file_is_opened_with_its_quotes() {
	let read = |path: &Path| match path.to_str() {
		Some("/list") => Ok(b"-one \"two words\" 'x y' a\\ b\n@/next".to_vec()),
		Some("/next") => Ok(b"last".to_vec()),
		Some("/ring") => Ok(b"@/ring".to_vec()),
		Some("/linker") => Ok(b"-lone --library=two".to_vec()),
		_ => Err(io::Error::from(io::ErrorKind::NotFound)),
	};

	assert_eq!(
		expanded(&argument_list("first @/list @gone"), &read).unwrap(),
		["first", "-one", "two words", "x y", "a b", "last", "@gone"]
	);
	assert_eq!(
		expanded(&argument_list("-Wl,-x,@/linker -Wl,-y,-z"), &read).unwrap(),
		argument_list("-Xlinker -x -Xlinker -lone --library=two -Wl,-y,-z")
	);
	drop(expanded(&argument_list("@/ring"), &read).unwrap_err());
}

#[test]
fn library_is_looked_for_as_the_linker_does() {
	let native = |name: &str| PathBuf::from(format!("/n/libnative.{name}"));
	let archive = [LinkInput::Archive(native("a"))];
	let shared = [LinkInput::Shared(native("so"))];

	for (text, expected) in [
		("-L/n -Wl,--library=native", &shared),
		("-L/n -Wl,--library,native", &shared),
		("-Wl,--library-path=/n -Wl,--library=native", &shared),
		("-Wl,--library-path,/n -l native", &shared),
		("-L/n -static -lnative", &archive),
		("-L/n -static-pie -lnative", &archive),
		("-L/n -lnative -static-pie", &archive),
		(
			"-L/n -Wl,--push-state,-Bstatic -lnative -Wl,--pop-state",
			&archive,
		),
		(
			"-L/n -Wl,--push-state,-Bstatic -Wl,--pop-state -lnative",
			&shared,
		),
		(
			"-L/n -Wl,-Bstatic,--push-state,-Bdynamic,--pop-state -lnative",
			&archive,
		),
	] {
		assert_eq!(link(text).input_list, expected, "{text}");
	}
}

#[test]
fn file_behind_an_option_is_an_input() {
	let list = || LinkInput::NameFile(PathBuf::from("/t/list"));
	let loader = || LinkInput::NameFile(PathBuf::from("/t/ld.so"));

	for (text, expected) in [
		("-Wl,--version-script=/t/list", vec![list()]),
		("-Wl,--version-script,/t/list", vec![list()]),
		("-Wl,--unknown=/t/list", vec![list()]),
		("-Wl,--unknown=/t/gone", vec![]),
		("-Wl,-dynamic-linker,/t/ld.so", vec![loader()]),
		("-Wl,-dynamic-linker,/t/gone", vec![]),
		("-Wl,-Map=/t/list", vec![]),
		("-Wl,-Map,/t/list", vec![]),
	] {
		let found = link(text);
		assert_eq!(found.input_list, expected, "{text}");
		assert_eq!(found.argument_list.len(), 1, "{text}");
	}
}
