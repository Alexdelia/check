use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const FOLDER: &str = ".git";
const INDEX: &[u8] = b"index";
const LINKED_FOLDER: &str = "worktrees";
const SHARED_INDEX_START: &[u8] = b"sharedindex.";

pub(crate) fn is_repository_index(path: &Path) -> bool {
	let is_index = path.file_name().is_some_and(|name| {
		name.as_bytes() == INDEX || name.as_bytes().starts_with(SHARED_INDEX_START)
	});
	is_index && path.parent().is_some_and(is_git_folder)
}

fn is_git_folder(folder: &Path) -> bool {
	folder.ends_with(FOLDER)
		|| folder
			.parent()
			.is_some_and(|around| around.ends_with(LINKED_FOLDER))
}
