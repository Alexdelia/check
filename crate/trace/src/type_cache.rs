use std::fs;
use std::path::Path;

const DIGIT_SEPARATOR: char = '.';
const MARK: &str = "CACHEDIR.TAG";
const OWN_NAME_LIST: [&str; 2] = [".gitignore", MARK];
const TOOL: &str = "created by mypy";

#[must_use]
pub fn type_cache_around(path: &Path) -> Option<&Path> {
	let is_own_name = path
		.file_name()
		.is_some_and(|name| OWN_NAME_LIST.iter().any(|known| name == *known));
	let versioned = path
		.ancestors()
		.find(|folder| is_version(folder))
		.and_then(Path::parent);
	versioned
		.or_else(|| path.parent().filter(|_| is_own_name))
		.filter(|folder| is_type_cache(folder))
}

#[must_use]
pub fn is_type_cache(folder: &Path) -> bool {
	fs::read_to_string(folder.join(MARK)).is_ok_and(|text| text.contains(TOOL))
}

fn is_version(folder: &Path) -> bool {
	let is_number =
		|text: &str| !text.is_empty() && text.bytes().all(|letter| letter.is_ascii_digit());
	folder
		.file_name()
		.and_then(|name| name.to_str()?.split_once(DIGIT_SEPARATOR))
		.is_some_and(|(major, minor)| is_number(major) && is_number(minor))
}
