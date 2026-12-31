use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{PlanState, PlannedCheck};
use trace::{Journal, Reason, Supervised, Supervisor, Trace, probe};

use crate::attempt::TraceWish;
use crate::check_end::Warning;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::execution::Execution;
use crate::watch_memory::{forget_unwatchable, unwatchable};

const UNKNOWN: &str = "it ran without a trace";

#[derive(Clone, Debug)]
pub(crate) struct Tracer {
	journal: Journal,
	supervisor: Arc<Supervisor>,
}

#[derive(Clone, Debug)]
pub(crate) enum Tracing {
	By(Tracer),
	Refused,
	Unasked,
	Without(String),
}

#[derive(Clone, Debug)]
pub(crate) enum RunTrace {
	Refused,
	Traced(Arc<Trace>),
	Unasked,
	Without(String),
}

impl Tracer {
	pub(crate) fn expect(&self) -> Supervised {
		self.supervisor.expect(&self.journal)
	}
}

impl Tracing {
	pub(crate) const fn tracer(&self) -> Option<&Tracer> {
		match self {
			Self::By(tracer) => Some(tracer),
			Self::Refused | Self::Unasked | Self::Without(_) => None,
		}
	}
}

pub(crate) fn can_trace<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, bool> {
	Box::pin(async move {
		match &execution.prepared.tracing {
			Tracing::By(_) => true,
			Tracing::Refused | Tracing::Without(_) => false,
			Tracing::Unasked => {
				known_cause(job).await.is_none() && job.run.supervisor().await.is_ok()
			}
		}
	})
}

fn known_cause<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		let store = job.run.opened.store.clone();
		let identity = job.ready.identity;
		let is_forced = job.run.opened.is_forced;
		let now = job.run.session.clock().now();
		let known = on_thread(move || {
			if is_forced {
				forget_unwatchable(&store, &identity, now).map(|()| None)
			} else {
				unwatchable(&store, &identity, now)
			}
		})
		.await
		.flatten();
		known.unwrap_or_else(|error| {
			job.run.warn_cache(&error);
			None
		})
	})
}

pub(crate) fn run_trace<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, io::Result<RunTrace>> {
	Box::pin(async move {
		let tracer = match &execution.prepared.tracing {
			Tracing::By(tracer) => tracer,
			Tracing::Refused => return Ok(RunTrace::Refused),
			Tracing::Unasked => return Ok(RunTrace::Unasked),
			Tracing::Without(cause) => return Ok(RunTrace::Without(cause.clone())),
		};
		let refusal = execution.step.trace_report.borrow().refusal();
		match refusal {
			Some(Reason::Gone) => Ok(RunTrace::Without(Reason::Gone.to_string())),
			Some(reason) => {
				tell_refusal(job.run, &reason.to_string());
				Ok(RunTrace::Refused)
			}
			None => {
				let journal = tracer.journal.clone();
				on_thread(move || RunTrace::Traced(Arc::new(journal.take_trace()))).await
			}
		}
	})
}

pub(crate) fn planned_refusal(check_list: &[Arc<PlannedCheck>]) -> Option<String> {
	let runs_recorded = check_list.iter().any(|planned| {
		planned.check.recorded
			&& matches!(&planned.state, PlanState::Ready(ready) if !ready.run_list.is_empty())
	});
	runs_recorded
		.then(probe)?
		.err()
		.map(|reason| refusal_text(&reason.to_string()))
}

fn refusal_text(reason: &str) -> String {
	format!(
		"cannot trace what a check reads, {reason}: no result with input = \"recorded\" is stored"
	)
}

fn tell_refusal(run: &CheckRun<'_>, reason: &str) {
	run.warn_once(&Warning::new(refusal_text(reason)));
}

pub(crate) fn tracing<'call>(
	job: &'call CheckJob<'call>,
	wish: TraceWish,
) -> LocalFuture<'call, Tracing> {
	Box::pin(async move {
		let is_recorded = job.planned.check.recorded;
		if !is_recorded && wish != TraceWish::Proof {
			return Tracing::Unasked;
		}
		if wish == TraceWish::Never {
			let change = job.attempt.change.as_ref();
			return Tracing::Without(
				change.map_or_else(|| UNKNOWN.to_owned(), |known| known.cause.clone()),
			);
		}
		if let Some(cause) = known_cause(job).await {
			return Tracing::Without(cause);
		}
		match job.run.supervisor().await {
			Ok(supervisor) => Tracing::By(Tracer {
				journal: Journal::default(),
				supervisor,
			}),
			Err(reason) => {
				if is_recorded {
					tell_refusal(job.run, &reason);
				}
				Tracing::Refused
			}
		}
	})
}
