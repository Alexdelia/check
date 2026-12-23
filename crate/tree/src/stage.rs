use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::git_env::with_index;
use crate::{Git, GitError};

pub(crate) fn stage(
	git: &Git<'_>,
	index_file: Option<&Path>,
	path_list: &[PathBuf],
) -> Result<(), GitError> {
	if path_list.is_empty() {
		return Ok(());
	}
	let mut input = Vec::new();
	for path in path_list {
		input.extend_from_slice(path.as_os_str().as_bytes());
		input.push(0);
	}
	let call = with_index(
		git.steady_call(&["add", "--pathspec-from-file=-", "--pathspec-file-nul"]),
		index_file,
	)
	.env("GIT_LITERAL_PATHSPECS", "1")
	.with_stdin(input);
	git.passed(&call).map(drop)
}
