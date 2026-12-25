use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const SEPARATOR: u8 = b':';

pub(crate) fn added_entry_list<'path>(shell: &'path OsStr, handed: &OsStr) -> Vec<&'path OsStr> {
	let handed_list = entry_list(handed);
	let shell_list = entry_list(shell);
	shell_list
		.iter()
		.enumerate()
		.filter(|&(position, entry)| {
			!handed_list.contains(entry)
				&& !shell_list.iter().take(position).any(|other| other == entry)
		})
		.map(|(_, entry)| *entry)
		.collect()
}

pub(crate) fn entry_list(path: &OsStr) -> Vec<&OsStr> {
	path.as_bytes()
		.split(|byte| *byte == SEPARATOR)
		.filter(|entry| !entry.is_empty())
		.map(OsStr::from_bytes)
		.collect()
}

pub(crate) fn finds_program(path: &OsStr, program: &str) -> bool {
	entry_list(path)
		.into_iter()
		.any(|entry| Path::new(entry).join(program).exists())
}
