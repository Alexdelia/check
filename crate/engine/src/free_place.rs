use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use tree::Snapshot;

use crate::check_job::CheckJob;
use crate::copy_request::copy_request;

pub(crate) fn refilled<'call>(
	job: &'call CheckJob<'call>,
	snapshot: Arc<Snapshot>,
) -> LocalFuture<'call, io::Result<()>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let request = copy_request(job.run);
		on_thread(move || workspace.refill(&snapshot, &request))
			.await?
			.map_err(io::Error::other)
	})
}

pub(crate) fn free_snapshot<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<Option<Snapshot>>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let request = copy_request(job.run);
		on_thread(move || workspace.snapshot(&request))
			.await?
			.map_err(io::Error::other)
	})
}
