use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt as _;

use crate::printed_env::printed_env;

#[test]
fn every_variable_is_read() {
	let variable_map = printed_env(b"B=1=2\nx\0C=\0D=\xff\0nothing\0");
	assert_eq!(variable_map.len(), 3);
	assert_eq!(variable_map[OsStr::new("B")], "1=2\nx");
	assert_eq!(variable_map[OsStr::new("C")], "");
	assert_eq!(
		variable_map[OsStr::new("D")],
		OsString::from_vec(b"\xff".to_vec())
	);
}
