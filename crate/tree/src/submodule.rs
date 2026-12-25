use std::fs;
use std::path::Path;

use capture::Capture;

use crate::resolved_tree::absent_id;
use crate::{GitError, ObjectId, discovery, plain_tree};

pub(crate) fn submodule_id(
	capture: &dyn Capture,
	directory: &Path,
	recorded: ObjectId,
) -> Result<ObjectId, GitError> {
	let own_root =
		fs::canonicalize(directory).map_err(|source| GitError::file(directory, source))?;
	let Some(git) = discovery::from_directory(capture, directory)?
		.filter(|git| git.root() == Some(own_root.as_path()))
	else {
		let content = GitError::at(directory, plain_tree)?;
		return Ok(if content.is_empty() {
			absent_id(&recorded)
		} else {
			content.content_id(recorded.format())
		});
	};
	let content = git.worktree_tree()?.tree;
	match git.head()? {
		Some(head) if git.commit_tree(&head)? == content => Ok(head),
		_ => Ok(content.content_id(recorded.format())),
	}
}
