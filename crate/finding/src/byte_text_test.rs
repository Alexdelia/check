use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::byte_text::{decode, path, readable};

#[test]
fn invalid_byte_comes_back_in_a_path() {
	let byte_list = b"src/caf\xe9\xff.rs";
	let text = decode(byte_list);
	assert_eq!(path(&text), Path::new(OsStr::from_bytes(byte_list)));
	assert_eq!(readable(&text), "src/caf\u{fffd}\u{fffd}.rs");
}

#[test]
fn valid_text_is_untouched() {
	let text = decode("src/\u{e9}\u{1f600}.rs".as_bytes());
	assert_eq!(text, "src/\u{e9}\u{1f600}.rs");
	assert_eq!(path(&text), Path::new("src/\u{e9}\u{1f600}.rs"));
	assert_eq!(readable(&text), text);
}
