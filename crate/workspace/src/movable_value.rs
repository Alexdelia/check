use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use setting::ROOT_PLACEHOLDER;

const SEPARATOR: u8 = b':';

pub(crate) fn inside(path: &Path, root: &Path) -> Option<PathBuf> {
	if !path.is_absolute() {
		return None;
	}
	if let Ok(known) = path.strip_prefix(root) {
		return Some(known.to_path_buf());
	}
	let folder = fs::canonicalize(path.parent()?).ok()?;
	let real = folder.join(path.file_name()?);
	real.strip_prefix(root).ok().map(Path::to_path_buf)
}

pub(crate) fn movable(value: &OsStr, root: &Path) -> Vec<u8> {
	if is_list(value) {
		return rewritten(value.as_bytes(), |entry| movable_entry(entry, root));
	}
	movable_entry(value.as_bytes(), root)
}

pub(crate) fn placed(value: &[u8], root: &Path, active_list: &[PathBuf]) -> Option<OsString> {
	let single = OsString::from_vec(placed_entry(value, root));
	let path = Path::new(&single);
	if path.is_relative() || path.exists() {
		return Some(single);
	}
	let list = OsString::from_vec(rewritten(value, |entry| placed_entry(entry, root)));
	let leads_into_the_active = list
		.as_bytes()
		.split(|byte| *byte == SEPARATOR)
		.map(|entry| Path::new(OsStr::from_bytes(entry)))
		.any(|entry| active_list.iter().any(|folder| entry.starts_with(folder)) && entry.exists());
	leads_into_the_active.then_some(list)
}

fn is_list(value: &OsStr) -> bool {
	value.as_bytes().contains(&SEPARATOR) && !Path::new(value).exists()
}

fn movable_entry(entry: &[u8], root: &Path) -> Vec<u8> {
	let Some(inside) = inside(Path::new(OsStr::from_bytes(entry)), root) else {
		return entry.to_vec();
	};
	let mut text = ROOT_PLACEHOLDER.as_bytes().to_vec();
	if !inside.as_os_str().is_empty() {
		text.push(b'/');
		text.extend(inside.as_os_str().as_bytes());
	}
	text
}

fn placed_entry(entry: &[u8], root: &Path) -> Vec<u8> {
	entry.strip_prefix(ROOT_PLACEHOLDER.as_bytes()).map_or_else(
		|| entry.to_vec(),
		|inside| [root.as_os_str().as_bytes(), inside].concat(),
	)
}

fn rewritten(list: &[u8], rewrite: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
	list.split(|byte| *byte == SEPARATOR)
		.map(rewrite)
		.collect::<Vec<_>>()
		.join(&SEPARATOR)
}
