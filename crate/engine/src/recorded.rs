use std::io;
use std::iter::once;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::Trace;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::trace_report::FirstRun;

#[derive(Clone, Debug)]
pub(crate) struct OwnTrace {
	is_partial: bool,
	root: PathBuf,
	started: Timestamp,
	trace: Arc<Trace>,
}

impl OwnTrace {
	pub(crate) fn of(execution: &Execution<'_>, trace: Arc<Trace>) -> Self {
		Self {
			is_partial: false,
			root: execution.admission.place.root.clone(),
			started: execution.prepared.started,
			trace,
		}
	}

	pub(crate) fn of_first(first: &FirstRun) -> Option<Self> {
		Some(Self {
			is_partial: true,
			root: first.root.clone(),
			started: first.started,
			trace: Arc::clone(first.trace.as_ref()?),
		})
	}
}

pub(crate) fn keep_promise<'call>(
	job: &'call CheckJob<'call>,
	outcome: RecordedOutcome,
	was_traced: bool,
) -> LocalFuture<'call, io::Result<bool>> {
	let store = job.run.opened.store.clone();
	let planned = Arc::clone(job.planned);
	let now = job.run.session.clock().now();
	Box::pin(async move {
		on_thread(move || planned.keep_promise(&store, outcome, now, was_traced)).await?
	})
}

pub(crate) fn keep_recorded<'call>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
	outcome: RecordedOutcome,
) -> LocalFuture<'call, io::Result<RecordEnd>> {
	Box::pin(async move {
		let workspace = Arc::clone(&job.run.opened.workspace);
		let listing = job.listing();
		let store = job.run.opened.store.clone();
		let planned = Arc::clone(job.planned);
		let run_folder_list: Vec<PathBuf> = once(job.run.lease_parent())
			.chain(job.run.private_path())
			.collect();
		let now = job.run.session.clock().now();
		on_thread(move || {
			planned.keep_recorded(&RecordedRun {
				counts_whole_tree: own.is_partial,
				now,
				outcome,
				run_folder_list: &run_folder_list,
				started: own.started,
				store: &store,
				trace: &own.trace,
				view: &workspace.view_of(listing.get(), &own.root),
			})
		})
		.await?
	})
}
