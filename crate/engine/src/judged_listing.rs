use std::sync::Arc;

use tree::WorktreeListing;
use workspace::Workspace;

use crate::attempt::Attempt;

#[derive(Clone, Debug)]
pub(crate) struct JudgedListing {
	renewed: Option<Arc<WorktreeListing>>,
	workspace: Arc<Workspace>,
}

impl JudgedListing {
	pub(crate) fn get(&self) -> &WorktreeListing {
		self.renewed.as_deref().unwrap_or(&self.workspace.listing)
	}

	pub(crate) fn new(workspace: &Arc<Workspace>, renewed: Option<Arc<WorktreeListing>>) -> Self {
		Self {
			renewed,
			workspace: Arc::clone(workspace),
		}
	}

	pub(crate) fn of(workspace: &Arc<Workspace>, attempt: &Attempt) -> Self {
		let renewed = attempt
			.listing
			.as_ref()
			.filter(|_| workspace.is_worktree())
			.map(Arc::clone);
		Self::new(workspace, renewed)
	}
}
