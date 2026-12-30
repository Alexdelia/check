use std::path::Path;

use crate::revision::parsed;
use crate::{Git, GitError, ObjectId};

pub(crate) fn last_change(
	git: &Git<'_>,
	revision: &str,
	path: &Path,
) -> Result<Option<ObjectId>, GitError> {
	let call = git
		.steady_call(&[
			"--literal-pathspecs",
			"rev-list",
			"--full-history",
			"--max-count=1",
			revision,
			"--",
		])
		.argument(path);
	let captured = git.passed(&call)?;
	if captured.stdout.trim_ascii().is_empty() {
		return Ok(None);
	}
	parsed(&call, &captured.stdout).map(Some)
}
