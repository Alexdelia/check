use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use setting::ROOT_PLACEHOLDER;

use crate::repo_path::inside;

const FOLDER_SEPARATOR: u8 = b'/';
const VALUE_END_LIST: [u8; 4] = *b" ,:;";

pub(crate) fn named_under_root(value: &[u8], root: &Path) -> Vec<PathBuf> {
	[ROOT_PLACEHOLDER.as_bytes(), root.as_os_str().as_bytes()]
		.into_iter()
		.flat_map(|start| tail_list(value, start))
		.flat_map(|tail| [tail, before_end(tail)])
		.filter_map(|tail| inside(Path::new(""), Path::new(OsStr::from_bytes(tail))))
		.filter(|path| !path.as_os_str().is_empty())
		.collect()
}

pub(crate) fn under_root<'program>(program: &'program Path, root: &Path) -> Option<&'program Path> {
	program
		.strip_prefix(ROOT_PLACEHOLDER)
		.or_else(|_| program.strip_prefix(root))
		.ok()
}

pub(crate) fn value_list(argument: &str) -> impl Iterator<Item = &str> {
	[
		Some(argument),
		argument.split_once('=').map(|(_, value)| value),
	]
	.into_iter()
	.flatten()
	.filter(|text| !text.is_empty())
}

fn before_end(tail: &[u8]) -> &[u8] {
	tail.split(|byte| VALUE_END_LIST.contains(byte))
		.next()
		.unwrap_or(tail)
}

fn tail_list<'value>(value: &'value [u8], start: &[u8]) -> Vec<&'value [u8]> {
	let prefix = [start, &[FOLDER_SEPARATOR]].concat();
	value
		.windows(prefix.len())
		.enumerate()
		.filter(|&(_, window)| window == prefix)
		.filter_map(|(position, _)| value.get(position.saturating_add(prefix.len())..))
		.collect()
}
