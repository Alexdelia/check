use tree::{Git, GitError, ObjectId};

use crate::{Target, Workspace};

const INDEX_FILE: &str = "index";

impl Workspace {
	#[must_use]
	pub fn shows_judged_repository(&self) -> bool {
		let Some(git) = &self.git else {
			return true;
		};
		match &self.target {
			Target::Commit(_) => self
				.head
				.is_some_and(|commit| self.stands_on(git, &commit).unwrap_or(false)),
			Target::Index(Some(file)) => {
				let judged = git.index_state(file);
				judged.is_some() && judged == git.index_state(&git.git_dir().join(INDEX_FILE))
			}
			Target::Index(None) | Target::Message(_) | Target::Worktree => true,
		}
	}

	fn stands_on(&self, git: &Git<'static>, commit: &ObjectId) -> Result<bool, GitError> {
		Ok(git.head()? == Some(*commit) && git.index_tree(None)? == self.listing.tree)
	}
}
