use std::collections::BTreeSet;
use std::io;
use std::iter::once;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use plan::{PlannedCheck, RecordEnd, RecordedOutcome, RecordedRun};
use trace::Trace;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::trace_report::FirstRun;

#[derive(Clone, Debug)]
pub(crate) struct OwnTrace {
	copied_list: Vec<(PathBuf, PathBuf)>,
	is_partial: bool,
	root: PathBuf,
	started: Timestamp,
	trace: Arc<Trace>,
}

impl OwnTrace {
	pub(crate) fn of(execution: &Execution<'_>, trace: Arc<Trace>) -> Self {
		Self {
			copied_list: execution.prepared.copied_list.clone(),
			is_partial: false,
			root: execution.admission.place.root.clone(),
			started: execution.prepared.started,
			trace,
		}
	}

	pub(crate) fn of_first(first: &FirstRun) -> Option<Self> {
		Some(Self {
			copied_list: first.copied_list.clone(),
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
) -> LocalFuture<'call, io::Result<bool>> {
	let store = job.run.opened.store.clone();
	let planned = Arc::clone(job.planned);
	let now = job.run.session.clock().now();
	Box::pin(async move { on_thread(move || planned.keep_promise(&store, outcome, now)).await? })
}

pub(crate) fn foreign_input<'call>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
) -> LocalFuture<'call, io::Result<Option<PathBuf>>> {
	with_run(job, own, RecordedOutcome::Passed, |planned, run| {
		plan::foreign_input(planned, run)
	})
}

pub(crate) fn keep_recorded<'call>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
	outcome: RecordedOutcome,
) -> LocalFuture<'call, io::Result<RecordEnd>> {
	with_run(job, own, outcome, PlannedCheck::keep_recorded)
}

fn with_run<'call, Output>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
	outcome: RecordedOutcome,
	act: impl FnOnce(&PlannedCheck, &RecordedRun<'_>) -> io::Result<Output> + Send + 'static,
) -> LocalFuture<'call, io::Result<Output>>
where
	Output: Send + 'static,
{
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
			act(
				&planned,
				&RecordedRun {
					copied_list: &own.copied_list,
					counts_whole_tree: own.is_partial,
					now,
					outcome,
					run_folder_list: &run_folder_list,
					started: own.started,
					store: &store,
					trace: &own.trace,
					view: &workspace.view_of(listing.get(), &own.root),
				},
			)
		})
		.await?
	})
}

pub(crate) fn unheld_used<'call>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
) -> LocalFuture<'call, io::Result<Vec<PathBuf>>> {
	let workspace = Arc::clone(&job.run.opened.workspace);
	with_run(job, own, RecordedOutcome::Passed, move |planned, run| {
		Ok(plan::unheld_used(planned, run, &workspace))
	})
}

pub(crate) fn unheld_wanted<'call>(
	job: &'call CheckJob<'call>,
	own: OwnTrace,
) -> LocalFuture<'call, io::Result<BTreeSet<PathBuf>>> {
	let workspace = Arc::clone(&job.run.opened.workspace);
	with_run(job, own, RecordedOutcome::Failed, move |planned, run| {
		Ok(plan::unheld_wanted(planned, run, &workspace))
	})
}
