use std::sync::Arc;

use app::Exit;
use capture::{LocalFuture, on_thread};
use workspace::{Target, Workspace};

use crate::run_error::RunError;

#[derive(Clone)]
pub(crate) struct IndexGuard(Arc<Workspace>);

impl IndexGuard {
	pub(crate) fn change(&self) -> Option<RunError> {
		let Self(workspace) = self;
		let (Some(git), Some(tree_id), Target::Index(index_file)) =
			(&workspace.git, &workspace.tree_id, &workspace.target)
		else {
			return None;
		};
		match git.staged_change(tree_id, index_file.as_deref()) {
			Err(error) => Some(RunError::new(Exit::Unavailable, error.to_string())),
			Ok(found) => found.map(|path| {
				RunError::new(
					Exit::Code(1),
					format!(
						"the index changed during the check: {path}, commit again",
						path = path.display()
					),
				)
			}),
		}
	}

	pub(crate) fn change_on_thread(&self) -> LocalFuture<'_, Option<RunError>> {
		Box::pin(async move {
			let guard = self.clone();
			on_thread(move || guard.change())
				.await
				.unwrap_or_else(|error| Some(RunError::new(Exit::OsError, error.to_string())))
		})
	}

	pub(crate) fn of(workspace: &Arc<Workspace>) -> Self {
		Self(Arc::clone(workspace))
	}
}
