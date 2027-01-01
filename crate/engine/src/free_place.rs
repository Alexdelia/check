use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::PlanState;
use tree::Snapshot;

use crate::check_job::CheckJob;
use crate::opened::Opened;

fn ignored_list(opened: &Opened) -> Vec<PathBuf> {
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

pub(crate) fn refilled<'call>(
	job: &'call CheckJob<'call>,
	snapshot: Arc<Snapshot>,
) -> LocalFuture<'call, io::Result<()>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let ignored_list = ignored_list(job.run.opened);
		on_thread(move || workspace.refill(&snapshot, &ignored_list))
			.await?
			.map_err(io::Error::other)
	})
}

pub(crate) fn free_snapshot<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<Option<Snapshot>>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let ignored_list = ignored_list(job.run.opened);
		on_thread(move || workspace.snapshot(&ignored_list))
			.await?
			.map_err(io::Error::other)
	})
}
