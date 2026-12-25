use std::fs::File;
use std::io::{self, ErrorKind, Read as _};
use std::path::{Path, PathBuf};

use crate::byte_path::{is_absolute, path_buf};
use crate::loader::loader;

const LONGEST_LINE: u64 = 256;

pub(crate) fn interpreter(program: &Path) -> io::Result<Option<PathBuf>> {
	let file = File::open(program)?;
	let mut start = Vec::new();
	let _: usize = (&file).take(LONGEST_LINE).read_to_end(&mut start)?;
	match named_by(&start) {
		None => loader(&file),
		Some(name) if is_absolute(name) => Ok(Some(path_buf(name.to_vec()))),
		Some(_) => Err(io::Error::new(
			ErrorKind::InvalidData,
			"its interpreter is found from an unknown folder",
		)),
	}
}

fn named_by(start: &[u8]) -> Option<&[u8]> {
	start
		.strip_prefix(b"#!")?
		.split(|byte| *byte == b'\n')
		.next()?
		.split(|byte| matches!(byte, b' ' | b'\t'))
		.find(|word| !word.is_empty())
		.filter(|word| !word.starts_with(b"["))
}
