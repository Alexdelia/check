use std::ffi::OsStr;
use std::path::Path;

const FILE_LIST: [&str; 3] = [".fslckout", ".git", "_FOSSIL_"];
const FOLDER_LIST: [&str; 9] = [
	".bzr", ".git", ".hg", ".jj", ".pijul", ".sl", ".svn", "CVS", "_darcs",
];

#[must_use]
pub fn is_in_version_store(path: &Path) -> bool {
	let is_store = |place: &Path, is_folder: bool| {
		place
			.file_name()
			.is_some_and(|name| is_version_store(name, is_folder))
	};
	is_store(path, false)
		|| path
			.ancestors()
			.skip(1)
			.any(|folder| is_store(folder, true))
}

#[must_use]
pub fn is_version_store(name: &OsStr, is_folder: bool) -> bool {
	let known_list: &[&str] = if is_folder { &FOLDER_LIST } else { &FILE_LIST };
	known_list.iter().any(|known| name == *known)
}
