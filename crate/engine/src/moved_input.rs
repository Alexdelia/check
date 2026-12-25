use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use tree::WorktreeListing;
use workspace::{Target, Workspace};

use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::input_stamp::InputStamp;
use crate::snapshot_extra::SnapshotExtra;
use crate::workplace::{Workplace, holds_same_key};

fn extra_file<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
	scratch: &'call Path,
	ended: u64,
) -> LocalFuture<'call, io::Result<Option<PathBuf>>> {
	Box::pin(async move {
		let workspace = &job.run.opened.workspace;
		let (Some(git), Some(tree)) = (&workspace.git, &workspace.tree_id) else {
			return Ok(None);
		};
		let extra = SnapshotExtra {
			capture: job.run.host.capture,
			common_dir: git.common_dir().to_path_buf(),
			index: scratch.join("index"),
			root: place.root.clone(),
			tree: tree.to_string(),
		};
		let found = job
			.run
			.snapshot_change
			.after(ended, move || extra.path_list())
			.await?;
		Ok(found.first().cloned())
	})
}

pub(crate) fn moved_input<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
	scratch: &'call Path,
	before: &'call InputStamp,
) -> LocalFuture<'call, io::Result<Option<PathBuf>>> {
	Box::pin(async move {
		if !place.is_snapshot {
			return moved_on_disk(job.run, job.planned, job.ready, before).await;
		}
		let ended = job.run.ticket();
		let after = stamped(job.ready, &place.root).await?;
		let changed = before.difference(&after);
		if changed.is_some() || job.is_file_unit() {
			return Ok(changed);
		}
		extra_file(job, place, scratch, ended).await
	})
}

fn changed_path(workspace: &Workspace, ready: &ReadyCheck, listing: &WorktreeListing) -> PathBuf {
	if let Target::Message(path) = &workspace.target {
		return path.clone();
	}
	let changed_set = listing.tree.difference(&workspace.listing.tree);
	changed_set
		.iter()
		.find(|path| ready.input_set.contains(*path))
		.or_else(|| changed_set.first())
		.cloned()
		.unwrap_or_else(|| PathBuf::from("a file it reads"))
}

fn moved_key(
	workspace: &Workspace,
	planned: &PlannedCheck,
	listing: &WorktreeListing,
) -> io::Result<Option<PathBuf>> {
	let PlanState::Ready(ready) = &planned.state else {
		return Ok(None);
	};
	let key_list = planned.key_list(&workspace.view_of(listing, &workspace.root))?;
	Ok((!holds_same_key(ready, &key_list)).then(|| changed_path(workspace, ready, listing)))
}

pub(crate) fn moved_message(moved: io::Result<Option<PathBuf>>) -> Option<String> {
	match moved {
		Err(error) => Some(format!(
			"cannot tell whether a file changed during the run: result not stored: {error}"
		)),
		Ok(moved_path) => moved_path.map(|path| {
			format!(
				"{path} changed during the run: result not stored",
				path = path.display()
			)
		}),
	}
}

pub(crate) fn stamped(
	ready: &ReadyCheck,
	root: &Path,
) -> LocalFuture<'static, io::Result<InputStamp>> {
	let input_set = ready.input_set.clone();
	let place = root.to_path_buf();
	Box::pin(on_thread(move || InputStamp::of(&place, &input_set)))
}

pub(crate) fn moved_on_disk<'call>(
	run: &'call CheckRun<'call>,
	planned: &'call Arc<PlannedCheck>,
	ready: &'call ReadyCheck,
	before: &'call InputStamp,
) -> LocalFuture<'call, io::Result<Option<PathBuf>>> {
	Box::pin(async move {
		let ended = run.ticket();
		let workspace = &run.opened.workspace;
		let after = stamped(ready, &workspace.root).await?;
		if let Some(path) = before.difference(&after) {
			return Ok(Some(path));
		}
		let known = Arc::clone(workspace);
		let listing = run
			.disk
			.after(ended, move || known.disk().map_err(io::Error::other))
			.await?;
		let judged = Arc::clone(workspace);
		let check = Arc::clone(planned);
		on_thread(move || moved_key(&judged, &check, &listing)).await?
	})
}
