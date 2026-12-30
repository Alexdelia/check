use std::path::Path;

use crate::{Git, GitError};

pub(crate) fn has_shown_file(git: &Git<'_>, path: &Path) -> Result<bool, GitError> {
	let call = git
		.steady_call(&[
			"--literal-pathspecs",
			"ls-files",
			"--cached",
			"--others",
			"--exclude-standard",
			"-z",
			"--",
		])
		.argument(path);
	git.passed(&call)
		.map(|captured| !captured.stdout.is_empty())
}
