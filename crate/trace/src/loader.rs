use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt as _;
use std::path::PathBuf;

use crate::byte_path::{is_absolute, path_buf};

const HEADER_LENGTH: usize = 64;
const LONGEST_PATH: usize = 4096;
const LOADER_SEGMENT: u64 = 3;
const MAGIC: &[u8] = b"\x7fELF\x02\x01";
const SEGMENT_LENGTH: usize = 56;

fn bytes_at(file: &File, offset: u64, length: usize) -> io::Result<Vec<u8>> {
	let mut byte_list = vec![0; length];
	let count = file.read_at(&mut byte_list, offset)?;
	byte_list.truncate(count);
	Ok(byte_list)
}

pub(crate) fn loader(program: &File) -> io::Result<Option<PathBuf>> {
	let header = bytes_at(program, 0, HEADER_LENGTH)?;
	if !header.starts_with(MAGIC) {
		return Ok(None);
	}
	let table = number(&header, 32, 8);
	let segment_length = number(&header, 54, 2);
	for at in 0..number(&header, 56, 2) {
		let offset = table.saturating_add(segment_length.saturating_mul(at));
		let segment = bytes_at(program, offset, SEGMENT_LENGTH)?;
		if number(&segment, 0, 4) == LOADER_SEGMENT {
			return path_at(program, number(&segment, 8, 8), number(&segment, 32, 8));
		}
	}
	Ok(None)
}

fn number(text: &[u8], start: usize, length: usize) -> u64 {
	text.iter()
		.skip(start)
		.take(length)
		.rev()
		.fold(0, |value, byte| (value << 8_u32) | u64::from(*byte))
}

fn path_at(program: &File, offset: u64, length: u64) -> io::Result<Option<PathBuf>> {
	let limit = usize::try_from(length).map_or(LONGEST_PATH, |whole| whole.min(LONGEST_PATH));
	let text = bytes_at(program, offset, limit)?;
	let path = text.split(|byte| *byte == 0).next().unwrap_or_default();
	Ok(is_absolute(path).then(|| path_buf(path.to_vec())))
}
