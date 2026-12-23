use std::ffi::OsStr;
use std::path::Path;

const EXCLUDE_FILE: &str = "info/exclude";
const FOLDER: &str = ".git";
const HEAD: &[u8] = b"HEAD";
const STATE_FILE_LIST: [&str; 3] = ["COMMIT_EDITMSG", "index", "packed-refs"];
const STATE_FOLDER_LIST: [&str; 3] = ["logs", "refs", "reftable"];

pub(crate) fn is_exclude_file(path: &Path) -> bool {
	path.ends_with(EXCLUDE_FILE)
}

pub(crate) fn is_repository_state(path: &Path) -> bool {
	let Some(name) = path.file_name() else {
		return false;
	};
	name == OsStr::new("HEAD") || (is_in_repository(path) && names_state(path, name))
}

fn is_in_repository(path: &Path) -> bool {
	path.components()
		.any(|component| component.as_os_str() == FOLDER)
}

fn names_state(path: &Path, name: &OsStr) -> bool {
	name.as_encoded_bytes().ends_with(HEAD)
		|| STATE_FILE_LIST.iter().any(|file| name == *file)
		|| path.components().any(|component| {
			STATE_FOLDER_LIST
				.iter()
				.any(|folder| component.as_os_str() == *folder)
		})
}
