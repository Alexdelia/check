use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::bookkeeping::is_bookkeeping;

const ACTIVE_PREFIX_LIST: [&[u8]; 4] = [
	b"CONDA_DEFAULT_ENV",
	b"CONDA_PREFIX",
	b"CONDA_PROMPT_MODIFIER",
	b"CONDA_SHLVL",
];
const JOINT: u8 = b'_';
const NIX_PREFIX: &[u8] = b"NIX_";

fn is_active_state(name: &OsStr) -> bool {
	ACTIVE_PREFIX_LIST
		.iter()
		.any(|prefix| name.as_bytes().starts_with(prefix))
}

#[must_use]
pub fn is_of_program(program: &str, name: &OsStr) -> bool {
	let prefix = prefix(program);
	prefix.len() > 1
		&& prefix != NIX_PREFIX
		&& name.as_bytes().starts_with(&prefix)
		&& !is_active_state(name)
		&& !is_bookkeeping(name)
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
