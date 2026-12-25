use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const ESCAPE: char = '\\';

pub(crate) fn path_text(path: &Path) -> String {
	path.to_str()
		.filter(|text| !text.contains(ESCAPE) && !text.contains(char::is_control))
		.map_or_else(
			|| path.as_os_str().as_bytes().escape_ascii().to_string(),
			ToOwned::to_owned,
		)
}
