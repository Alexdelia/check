use std::collections::BTreeSet;
use std::path::Path;

use tree::{Git, GitError, WorktreeListing, plain_tree};

use crate::file_failure::at;

pub(crate) fn disk_listing(
	git: Option<&Git<'static>>,
	root: &Path,
) -> Result<WorktreeListing, GitError> {
	if let Some(repository) = git {
		return repository.worktree_tree();
	}
	at(root, plain_tree).map(|tree| WorktreeListing {
		tree,
		untracked_set: BTreeSet::new(),
	})
}
