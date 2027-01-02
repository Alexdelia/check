use std::path::{Path, PathBuf};

use crate::Policy::FileName;
use crate::test_support::{report, stated_report};
use crate::{FileState, folded_name};

#[test]
fn names_windows_takes_pass() {
	for path in [
		"a b.c",
		".gitignore",
		"console.log",
		"auxiliary/com.txt",
		"com10.txt",
		"a/nulls",
		"\u{e9}.txt",
		"a.con",
		"a\u{7f}",
	] {
		assert_eq!(report(&FileName, path, ""), [""; 0], "{path}");
	}
}

#[test]
fn names_windows_refuses_are_told_once_per_file() {
	for (path, told) in [
		("a:b", "Windows takes no `:` in the name `a:b`"),
		("a?/b*", "Windows takes no `?` in the name `a?`"),
		("a\n", "Windows takes no `\\n` in the name `a\\n`"),
		(
			"a./b",
			"Windows takes no dot or space at the end of the name `a.`",
		),
		(
			"a ",
			"Windows takes no dot or space at the end of the name `a `",
		),
		("b/Aux.c", "Windows keeps the name `Aux.c` for a device"),
		("nul", "Windows keeps the name `nul` for a device"),
		(
			"lpt1.tar.gz",
			"Windows keeps the name `lpt1.tar.gz` for a device",
		),
	] {
		assert_eq!(report(&FileName, path, ""), [told], "{path}");
	}
}

#[test]
fn a_twin_is_named() {
	let state = FileState {
		twin: Some(PathBuf::from("readme.md")),
		..FileState::default()
	};
	assert_eq!(
		stated_report(&FileName, "README.md", "", &state),
		["differs from `readme.md` only by upper and lower case"]
	);
}

#[test]
fn a_folded_name_is_the_one_of_a_file_system_without_case() {
	assert_eq!(folded_name(Path::new("\u{c9}A/b")), "\u{e9}a/b".as_bytes());
}
