use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use crate::python_library::shim_root;

const SCRIPT_MARK: [u8; 2] = *b"#!";

pub(crate) fn is_script(program: &Path) -> bool {
	let mut start = [0; SCRIPT_MARK.len()];
	let is_marked = File::open(program)
		.and_then(|mut file| file.read_exact(&mut start))
		.is_ok_and(|()| start == SCRIPT_MARK);
	is_marked || shim_root(program).is_some()
}
