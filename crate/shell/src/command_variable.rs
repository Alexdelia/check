use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::bookkeeping::is_bookkeeping;

const JOINT: u8 = b'_';

#[must_use]
pub fn is_of_program(program: &str, name: &OsStr) -> bool {
	let prefix = prefix(program);
	prefix.len() > 1 && name.as_bytes().starts_with(&prefix) && !is_bookkeeping(name)
}

fn prefix(program: &str) -> Vec<u8> {
	let name: OsString = Path::new(program)
		.file_name()
		.unwrap_or_default()
		.to_owned();
	name.as_bytes()
		.iter()
		.map(|byte| {
			if byte.is_ascii_alphanumeric() {
				byte.to_ascii_uppercase()
			} else {
				JOINT
			}
		})
		.chain([JOINT])
		.collect()
}
