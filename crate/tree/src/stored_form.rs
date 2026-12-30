use tempfile::TempDir;

use crate::content::next_blob;
use crate::private_tree::PrivateTree;
use crate::{Git, GitError, StagedFile};

pub(crate) fn stored_form(
	git: &Git<'_>,
	file_list: &[StagedFile],
) -> Result<Vec<Vec<u8>>, GitError> {
	if file_list.is_empty() {
		return Ok(Vec::new());
	}
	let private = PrivateTree::new(git, file_list)?;
	let object = TempDir::new().map_err(|error| GitError::file(git.directory(), error))?;
	let call = |argument_list: &[&str]| {
		private
			.call(argument_list, None)
			.env("GIT_OBJECT_DIRECTORY", object.path())
	};
	let id_list = git
		.passed(&call(&["hash-object", "-w", "--stdin-paths"]).with_stdin(private.quoted_input()))?
		.stdout;
	let read = call(&["cat-file", "--batch"]).with_stdin(id_list);
	let output = git.passed(&read)?.stdout;
	let mut rest = output.as_slice();
	file_list
		.iter()
		.map(|_| next_blob(&mut rest).ok_or_else(|| GitError::output(&read)))
		.collect()
}
