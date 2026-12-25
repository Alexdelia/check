use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::path_text::path_text;

#[test]
fn different_paths_never_share_a_text() {
	let name_list: [&[u8]; 6] = [
		b"\xff.txt",
		b"\\xff.txt",
		b"a\nb",
		b"a\\nb",
		b"a\tb",
		b"a b",
	];
	let text_set: BTreeSet<String> = name_list
		.iter()
		.map(|name| path_text(Path::new(OsStr::from_bytes(name))))
		.collect();
	assert_eq!(text_set.len(), name_list.len());
	assert!(!text_set.iter().any(|text| text.contains(char::is_control)));
}

#[test]
fn plain_path_is_its_own_text() {
	assert_eq!(path_text(Path::new("a/\u{e9} b.txt")), "a/\u{e9} b.txt");
}
