use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::compiled_source::normal;

const CALL_LIST: [&str; 4] = ["include!(", "include_bytes!(", "include_str!(", "#[path ="];
const JOINED: &str = "concat!(";
const MANIFEST: &str = "Cargo.toml";
const PACKAGE_VARIABLE: &str = "CARGO_MANIFEST_DIR";
const QUOTE: char = '"';
const RUST_EXTENSION: &str = "rs";
const UNDOCUMENTED_LIST: [&str; 3] = ["benches", "examples", "tests"];

pub fn included_file_set<'path, PathList>(root: &Path, path_list: PathList) -> BTreeSet<PathBuf>
where
	PathList: Iterator<Item = &'path PathBuf>,
{
	path_list
		.filter(|path| is_documented(path))
		.map(|path| root.join(path))
		.filter_map(|path| Some((fs::read_to_string(&path).ok()?, path)))
		.flat_map(|(text, path)| included_list(&text, &path))
		.collect()
}

fn included_list(text: &str, source: &Path) -> Vec<PathBuf> {
	CALL_LIST
		.iter()
		.flat_map(|call| text.split(call).skip(1))
		.filter_map(|after| target(after.trim_start(), source))
		.map(|path| normal(&path))
		.collect()
}

fn is_documented(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
		&& !path.components().any(|part| {
			UNDOCUMENTED_LIST
				.iter()
				.any(|name| part.as_os_str() == *name)
		})
}

fn target(after: &str, source: &Path) -> Option<PathBuf> {
	let mut part_list = after.split(QUOTE);
	let start = part_list.next()?;
	let first = part_list.next()?;
	if start.is_empty() {
		return Some(source.parent()?.join(first));
	}
	let is_from_package = start.starts_with(JOINED) && first == PACKAGE_VARIABLE;
	let inside = part_list.nth(1).filter(|_| is_from_package)?;
	let package = source
		.ancestors()
		.skip(1)
		.find(|folder| folder.join(MANIFEST).is_file())?;
	Some(package.join(inside.trim_start_matches('/')))
}
