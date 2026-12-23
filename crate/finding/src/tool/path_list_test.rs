use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Parser;
use crate::test_support::{parse_both, view};

#[test]
fn every_line_is_a_path() {
	let parsed = parse_both(
		&Parser::PathList,
		b"src/a b.rs\n\ncaf\xe9\nsrc/a b.rs\n",
		b"2 files\n",
	);
	assert_eq!(
		view(&parsed),
		[
			"error src/a b.rs reported [-]",
			"error caf\u{fffd} reported [-]"
		]
	);
	assert_eq!(
		parsed.finding_list[1].path.as_deref(),
		Some(Path::new(OsStr::from_bytes(b"caf\xe9")))
	);
	assert_eq!(
		parsed.text,
		"src/a b.rs\n\ncaf\u{fffd}\nsrc/a b.rs\n2 files"
	);
}

#[test]
fn stdin_has_no_path() {
	let parsed = parse_both(&Parser::PathList, b"<stdin>\n", b"");
	assert_eq!(view(&parsed), ["error  reported [-]"]);
	assert_eq!(parsed.finding_list[0].path, None);
	assert_eq!(parsed.text, "<stdin>");
}
