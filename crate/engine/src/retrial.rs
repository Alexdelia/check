use std::io;
use std::sync::Arc;

use crate::attempt::TraceWish;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::ruling::Outcome;
use crate::trace_report::{Change, FirstRun, Seen, TraceRetry};
use crate::tracing::RunTrace;

#[derive(Clone, Debug)]
pub(crate) struct Retrial {
	pub change: Option<Change>,
	pub wish: TraceRetry,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RunEnd<'run> {
	pub is_over_limit: bool,
	pub outcome: Outcome,
	pub trace: Option<&'run io::Result<RunTrace>>,
}

pub(crate) fn retrial(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	end: RunEnd<'_>,
) -> Option<Retrial> {
	let report = execution.step.trace_report.borrow();
	let seen = Seen {
		is_over_limit: end.is_over_limit,
		is_signal_known: job.attempt.trace == TraceWish::Again,
		outcome: end.outcome,
		spent: execution.step.stopwatch.spent(),
	};
	let is_doubtful_proof = execution.is_watched(job) && end.outcome != Outcome::Passed;
	let wish = if is_doubtful_proof {
		TraceRetry::Untraced
	} else {
		report.retry(&seen)?
	};
	let change = report.kind(&seen).map(|kind| Change {
		cause: report.cause(kind, end.outcome),
		first: first_run(execution, end),
		kind,
	});
	Some(Retrial { change, wish })
}

fn first_run(execution: &Execution<'_>, end: RunEnd<'_>) -> FirstRun {
	FirstRun {
		copied_list: execution.prepared.copied_list.clone(),
		outcome: end.outcome,
		root: execution.admission.place.root.clone(),
		started: execution.prepared.started,
		trace: match end.trace {
			Some(Ok(RunTrace::Traced(trace))) => Some(Arc::clone(trace)),
			_ => None,
		},
	}
}
