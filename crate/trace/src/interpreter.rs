use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use crate::byte_path::{is_absolute, path_buf};

const LONGEST_LINE: u64 = 256;

pub(crate) fn interpreter(program: &Path) -> io::Result<Option<PathBuf>> {
	let mut start = Vec::new();
	let _: usize = File::open(program)?
		.take(LONGEST_LINE)
		.read_to_end(&mut start)?;
	Ok(named_by(&start))
}

fn named_by(start: &[u8]) -> Option<PathBuf> {
	start
		.strip_prefix(b"#!")?
		.split(|byte| *byte == b'\n')
		.next()?
		.split(|byte| matches!(byte, b' ' | b'\t'))
		.find(|word| !word.is_empty())
		.filter(|word| is_absolute(word))
		.map(|word| path_buf(word.to_vec()))
}
