use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::shell_word::{shell_word, shown_shell_word};

#[test]
fn space_dollar_and_quote_are_literal() {
	assert_eq!(
		shell_word(Path::new("/a b/$c/it's\"`")),
		br#"'/a b/$c/it'\''s"`'"#
	);
}

#[test]
fn bytes_out_of_utf8_are_kept_and_shown_lossy() {
	let path = Path::new(OsStr::from_bytes(b"/\xff"));
	assert_eq!(shell_word(path), b"'/\xff'");
	assert_eq!(shown_shell_word(path), "'/\u{fffd}'");
}
