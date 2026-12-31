use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::Trace;

use crate::check_job::CheckJob;
use crate::execution::Execution;

pub(crate) fn keep_recorded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: Arc<Trace>,
	outcome: RecordedOutcome,
) -> LocalFuture<'call, io::Result<RecordEnd>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let listing = job.listing();
		let store = job.run.opened.store.clone();
		let planned = Arc::clone(job.planned);
		let root = execution.admission.place.root.clone();
		let run_folder_list: Vec<PathBuf> = job.run.private_path().into_iter().collect();
		let started = execution.prepared.started;
		let now = job.run.session.clock().now();
		on_thread(move || {
			planned.keep_recorded(&RecordedRun {
				now,
				outcome,
				run_folder_list: &run_folder_list,
				started,
				store: &store,
				trace: &trace,
				view: &workspace.view_of(listing.get(), &root),
			})
		})
		.await?
	})
}
