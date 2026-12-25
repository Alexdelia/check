use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use once::Key;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use tokio::sync::OnceCell;
use tree::{Snapshot, WorktreeListing};
use workspace::Workspace;

use crate::opened::Opened;

const TARGET_FOLDER: &str = "target";
const WORKTREE_TARGET_FOLDER: &str = "target/check";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Workplace {
	pub is_snapshot: bool,
	pub root: PathBuf,
	pub target: PathBuf,
}

#[derive(Debug, Default)]
pub(crate) struct PlaceChoice {
	disk: OnceCell<Option<Arc<WorktreeListing>>>,
	snapshot: OnceCell<Snapshot>,
}

impl PlaceChoice {
	fn disk<'run>(
		&'run self,
		workspace: &'run Arc<Workspace>,
	) -> LocalFuture<'run, Option<Arc<WorktreeListing>>> {
		Box::pin(async move {
			self.disk
				.get_or_init(async || {
					let known = Arc::clone(workspace);
					on_thread(move || known.disk().ok().map(Arc::new))
						.await
						.ok()
						.flatten()
				})
				.await
				.clone()
		})
	}

	fn is_on_disk<'run>(
		&'run self,
		workspace: &'run Arc<Workspace>,
		planned: &'run Arc<PlannedCheck>,
	) -> LocalFuture<'run, bool> {
		Box::pin(async move {
			let Some(listing) = self.disk(workspace).await else {
				return false;
			};
			let known = Arc::clone(workspace);
			let check = Arc::clone(planned);
			on_thread(move || holds_target(&known, &check, &listing))
				.await
				.unwrap_or(false)
		})
	}

	pub(crate) fn of<'run>(
		&'run self,
		opened: &'run Opened,
		planned: &'run Arc<PlannedCheck>,
	) -> LocalFuture<'run, io::Result<Workplace>> {
		Box::pin(async move {
			let workspace = &opened.workspace;
			if workspace.is_worktree() || self.is_on_disk(workspace, planned).await {
				return Ok(Workplace::worktree(&workspace.root));
			}
			let snapshot = self
				.snapshot
				.get_or_try_init(async || {
					let known = Arc::clone(workspace);
					let ignored_list = ignored_list(opened);
					on_thread(move || known.snapshot(&ignored_list))
						.await?
						.map_err(io::Error::other)
				})
				.await?;
			let root = snapshot.root().to_path_buf();
			Ok(Workplace {
				is_snapshot: true,
				target: root
					.parent()
					.unwrap_or_else(|| Path::new("/"))
					.join(TARGET_FOLDER),
				root,
			})
		})
	}
}

impl Workplace {
	pub(crate) fn worktree(root: &Path) -> Self {
		Self {
			is_snapshot: false,
			root: root.to_path_buf(),
			target: root.join(WORKTREE_TARGET_FOLDER),
		}
	}
}

pub(crate) fn holds_same_key(ready: &ReadyCheck, key_list: &[Option<Key>]) -> bool {
	key_list.len() == ready.run_list.len()
		&& ready
			.run_list
			.iter()
			.zip(key_list)
			.all(|(unit, key)| *key == Some(unit.key))
}

fn holds_target(workspace: &Workspace, planned: &PlannedCheck, listing: &WorktreeListing) -> bool {
	let PlanState::Ready(ready) = &planned.state else {
		return false;
	};
	planned
		.key_list(&workspace.view_of(listing, &workspace.root))
		.is_ok_and(|key_list| holds_same_key(ready, &key_list))
}

pub(crate) fn ignored_list(opened: &Opened) -> Vec<PathBuf> {
	opened
		.check_list
		.iter()
		.filter_map(|planned| match &planned.state {
			PlanState::Ready(ready) => Some(&ready.ignored_list),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		})
		.flatten()
		.cloned()
		.collect()
}
