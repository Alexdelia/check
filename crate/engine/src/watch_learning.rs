use capture::LocalFuture;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::kept::stored;
use crate::ruling::Outcome;
use crate::watch_memory::WatchMemory;

pub(crate) fn remembered_watch<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	outcome: Outcome,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let has_trace = execution.prepared.tracing.tracer().is_some()
			&& execution.step.trace_report.borrow().refusal().is_none();
		let change = job.attempt.change.clone();
		if !has_trace && change.is_none() {
			return;
		}
		let store = job.run.opened.store.clone();
		let identity = job.ready.identity;
		let now = job.run.session.clock().now();
		stored(job, move || {
			let known = WatchMemory::of(&store, &identity, now)?;
			let next = change.filter(|_| !has_trace).map_or_else(
				|| known.clone().traced(),
				|found| known.clone().learned(&found, outcome),
			);
			if next == known {
				return Ok(());
			}
			next.keep(&store, &identity)
		})
		.await;
	})
}
