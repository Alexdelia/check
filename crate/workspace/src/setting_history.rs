use std::path::Path;

use tree::{BaseSource, Git, ObjectId, Tree};

use crate::{OpenRequest, Target};

const HEAD: &str = "HEAD";

#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingHistory<'history> {
	pub git: Option<&'history Git<'static>>,
	pub request: &'history OpenRequest,
}

#[derive(Clone, Debug)]
pub(crate) struct Removal {
	pub commit: ObjectId,
	pub tree: Tree,
}

impl SettingHistory<'_> {
	pub(crate) fn before(&self, path: &Path) -> Option<Tree> {
		let git = self.git?;
		let commit = match &self.request.target {
			Target::Commit(_) if !self.request.setting.is_hook => return None,
			Target::Commit(revision) => {
				let pushed = git.commit(revision).ok()??;
				let base = git.base(None, &pushed, BaseSource::Remote).ok().flatten();
				let Some(found) = base else {
					return self.removal(path).map(|found| found.tree);
				};
				found.commit
			}
			Target::Index(_) | Target::Message(_) | Target::Worktree => git.head().ok()??,
		};
		git.commit_tree(&commit).ok()
	}

	pub(crate) fn held_together(&self, path: &Path, other: &Path) -> bool {
		let holds_both = |tree: &Tree| tree.contains(path) && tree.contains(other);
		self.before(path).is_some_and(|tree| holds_both(&tree))
			|| self
				.removal(path)
				.is_some_and(|found| holds_both(&found.tree))
	}

	pub(crate) fn removal(&self, path: &Path) -> Option<Removal> {
		let git = self.git?;
		let revision = match &self.request.target {
			Target::Commit(revision) => revision,
			Target::Index(_) | Target::Message(_) | Target::Worktree => HEAD,
		};
		let commit = git.last_change(revision, path).ok()??;
		let tree = (1..)
			.map_while(|number: usize| git.commit(&format!("{commit}^{number}")).ok()?)
			.filter_map(|parent| git.commit_tree(&parent).ok())
			.find(|tree| tree.contains(path))?;
		Some(Removal { commit, tree })
	}
}
