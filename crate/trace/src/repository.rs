use std::ffi::OsStr;
use std::path::Path;

use crate::Access;

const EXCLUDE_FILE: &str = "info/exclude";
const FOLDER: &str = ".git";
const HEAD: &str = "HEAD";
const POINTER_FILE_LIST: [&str; 2] = ["commondir", "gitdir"];

fn is_exclude_file(path: &Path) -> bool {
	path.ends_with(EXCLUDE_FILE)
}

pub(crate) fn is_repository_state(path: &Path, access: Access) -> bool {
	if is_inside_repository(path) {
		!is_exclude_file(path) && !has_name_of(path, &POINTER_FILE_LIST)
	} else if has_name_of(path, &[FOLDER]) {
		access == Access::List
	} else {
		access != Access::Absent && has_name_of(path, &[HEAD])
	}
}

#[must_use]
pub fn is_repository_place(path: &Path) -> bool {
	is_exclude_file(path) || has_name_of(path, &POINTER_FILE_LIST) || has_name_of(path, &[FOLDER])
}

fn has_name_of(path: &Path, list: &[&str]) -> bool {
	path.file_name()
		.is_some_and(|name| list.iter().any(|expected| name == OsStr::new(expected)))
}

fn is_inside_repository(path: &Path) -> bool {
	path.parent().is_some_and(|folder| {
		folder
			.components()
			.any(|component| component.as_os_str() == FOLDER)
	})
}
