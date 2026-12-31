use std::fs::File;
use std::io::{self, ErrorKind, Read as _};
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::byte_path::{is_absolute, path_buf};
use crate::loader::loader;

const LONGEST_LINE: u64 = 256;

pub(crate) fn interpreter(program: &Path) -> io::Result<Option<PathBuf>> {
	match interpreter_name(program)? {
		None => Ok(None),
		Some(name) if is_absolute(&name) => Ok(Some(path_buf(name))),
		Some(_) => Err(io::Error::new(
			ErrorKind::InvalidData,
			"its interpreter is found from an unknown folder",
		)),
	}
}

pub(crate) fn interpreter_name(program: &Path) -> io::Result<Option<Vec<u8>>> {
	let file = File::open(program)?;
	let mut start = Vec::new();
	let _: usize = (&file).take(LONGEST_LINE).read_to_end(&mut start)?;
	named_by(&start).map_or_else(
		|| Ok(loader(&file)?.map(|known| known.into_os_string().into_vec())),
		|name| Ok(Some(name.to_vec())),
	)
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
