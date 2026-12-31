use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use once::ContentHash;

pub(crate) const ABSENT: &str = "absent";
const UNREADABLE: &str = "unreadable";

pub(crate) fn content_text(path: &Path) -> String {
	match fs::metadata(path) {
		Ok(metadata) if metadata.is_file() => fs::read(path).map_or_else(
			|_| UNREADABLE.to_owned(),
			|byte_list| ContentHash::of(&byte_list).to_string(),
		),
		Err(error) if error.kind() == ErrorKind::PermissionDenied => UNREADABLE.to_owned(),
		Ok(_) | Err(_) => ABSENT.to_owned(),
	}
}
