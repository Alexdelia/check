use std::ffi::OsStr;
use std::path::Path;

use crate::marked_folder::TYPE_CACHE;

const DATABASE_END: &str = ".db";
const DATABASE_START: &str = "cache.";
const DIGIT_SEPARATOR: char = '.';
const KNOWN_FILE_LIST: [&str; 4] = [
	"builtins.meta.ff",
	"builtins.meta.json",
	"cache.0.db",
	"cache.db",
];
const META_END_LIST: [&str; 2] = [".meta.ff", ".meta.json"];

#[must_use]
pub fn is_type_memory(name: &OsStr) -> bool {
	name.to_str().is_some_and(|text| {
		let is_database = text.starts_with(DATABASE_START) && text.contains(DATABASE_END);
		is_database || META_END_LIST.iter().any(|end| text.ends_with(end))
	})
}

#[must_use]
pub fn type_cache_around(path: &Path) -> Option<&Path> {
	path.ancestors().find(|folder| {
		is_version(folder)
			&& folder
				.parent()
				.is_some_and(|cache| TYPE_CACHE.is_marked(cache))
			&& KNOWN_FILE_LIST
				.iter()
				.any(|name| folder.join(name).exists())
	})
}

fn is_version(folder: &Path) -> bool {
	let is_number =
		|text: &str| !text.is_empty() && text.bytes().all(|letter| letter.is_ascii_digit());
	folder
		.file_name()
		.and_then(|name| name.to_str()?.split_once(DIGIT_SEPARATOR))
		.is_some_and(|(major, minor)| is_number(major) && is_number(minor))
}
