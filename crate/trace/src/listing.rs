use std::fs::{self, FileType};
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::FileTypeExt as _;
use std::path::Path;

use once::ContentHash;

const NAME_END: u8 = 0;

pub(crate) fn listing<Counted>(folder: &Path, counts: Counted) -> io::Result<ContentHash>
where
	Counted: Fn(&Path) -> bool,
{
	let mut entry_list = Vec::new();
	for found in fs::read_dir(folder)? {
		let entry = found?;
		let name = entry.file_name();
		if counts(Path::new(&name)) {
			entry_list.push((name.into_vec(), kind(entry.file_type()?)));
		}
	}
	entry_list.sort_unstable();
	let byte_list: Vec<u8> = entry_list
		.into_iter()
		.flat_map(|(name, kind)| name.into_iter().chain([NAME_END, kind]))
		.collect();
	Ok(ContentHash::of(&byte_list))
}

fn is_special(file_type: FileType) -> bool {
	file_type.is_block_device()
		|| file_type.is_char_device()
		|| file_type.is_fifo()
		|| file_type.is_socket()
}

fn kind(file_type: FileType) -> u8 {
	if file_type.is_dir() {
		b'd'
	} else if file_type.is_symlink() {
		b'l'
	} else if is_special(file_type) {
		b's'
	} else {
		b'f'
	}
}
