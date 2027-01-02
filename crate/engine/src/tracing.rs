use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use trace::{Cut, Journal, Reason, Supervised, Supervisor, Trace};

use crate::attempt::TraceWish;
use crate::check_end::Warning;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::denied_write::write_guard;
use crate::execution::Execution;
use crate::kept::stored;
use crate::unproven_read::{needs_a_trace, refusal_warning};
use crate::watch_memory::WatchMemory;
use crate::workplace::Workplace;

const UNKNOWN: &str = "it ran without a trace";

#[derive(Clone, Debug)]
pub(crate) struct Tracer {
	is_proof: bool,
	journal: Journal,
	supervisor: Arc<Supervisor>,
}

#[derive(Clone, Debug)]
pub(crate) enum Tracing {
	By(Tracer),
	Refused,
	Unasked,
	Without(Warning),
}

#[derive(Clone, Debug)]
pub(crate) enum RunTrace {
	Refused,
	Traced(Arc<Trace>),
	Unasked,
	Without(Warning),
}

impl Tracer {
	pub(crate) fn denied_path(&self) -> Option<PathBuf> {
		self.journal.denied_path()
	}

	pub(crate) fn expect(&self, cut: Option<Cut>) -> Supervised {
		cut.map_or_else(
			|| self.supervisor.expect(&self.journal),
			|known| self.supervisor.expect_in_parts(&self.journal, known),
		)
	}

	pub(crate) const fn is_proof(&self) -> bool {
		self.is_proof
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
				watch_memory(job).await.obstacle().is_none() && job.run.supervisor().await.is_ok()
			}
		}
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
			Tracing::Without(warning) => return Ok(RunTrace::Without(warning.clone())),
		};
		let refusal = execution.step.trace_report.borrow().refusal();
		match refusal {
			Some(Reason::Gone) => Ok(RunTrace::Without(not_stored(&Reason::Gone.to_string()))),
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

fn not_stored(cause: &str) -> Warning {
	Warning::new(format!("{cause}: result not stored"))
}

fn skipped<'call>(job: &'call CheckJob<'call>, memory: WatchMemory) -> LocalFuture<'call, ()> {
	let store = job.run.opened.store.clone();
	let identity = job.ready.identity;
	stored(job, move || memory.skipped().keep(&store, &identity))
}

fn tell_refusal(run: &CheckRun<'_>, reason: &str) {
	if let Some(warning) = refusal_warning(&run.opened.check_list, reason) {
		run.warn_once(&warning);
	}
}

pub(crate) fn tracing<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
	wish: TraceWish,
) -> LocalFuture<'call, Tracing> {
	Box::pin(async move {
		let is_recorded = job.planned.check.recorded;
		let is_guarded = place.is_snapshot() && job.ready.environment.follows_import;
		if !is_recorded && !is_guarded && wish != TraceWish::Proof {
			return untraced(job).await;
		}
		if wish == TraceWish::Never {
			let change = job.attempt.change.as_ref();
			return Tracing::Without(not_stored(
				change.map_or(UNKNOWN, |known| known.cause.as_str()),
			));
		}
		let memory = watch_memory(job).await;
		if let Some(cause) = memory.obstacle() {
			let warning = Warning {
				help: Some(format!(
					"check --force {name} traces it again",
					name = job.planned.check.name
				)),
				..not_stored(&format!("{cause}, as seen in an earlier run"))
			};
			if is_recorded {
				skipped(job, memory).await;
			}
			return Tracing::Without(warning);
		}
		match job.run.supervisor().await {
			Ok(supervisor) => Tracing::By(Tracer {
				is_proof: wish == TraceWish::Proof,
				journal: Journal::guarded_by(write_guard(job, place)),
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

fn untraced<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Tracing> {
	Box::pin(async move {
		if !needs_a_trace(job.planned) {
			return Tracing::Unasked;
		}
		job.run
			.trace_refusal()
			.await
			.map_or(Tracing::Unasked, |reason| {
				tell_refusal(job.run, &reason);
				Tracing::Refused
			})
	})
}

pub(crate) fn watch_memory<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, WatchMemory> {
	Box::pin(async move {
		let store = job.run.opened.store.clone();
		let identity = job.ready.identity;
		let is_forced = job.run.opened.is_forced;
		let now = job.run.session.clock().now();
		let known = on_thread(move || {
			let known = WatchMemory::of(&store, &identity, now)?;
			if !is_forced || known == WatchMemory::default() {
				return Ok(known);
			}
			let nothing = WatchMemory::default();
			nothing.keep(&store, &identity).map(|()| nothing)
		})
		.await
		.flatten();
		known.unwrap_or_else(|error| {
			job.run.warn_cache(&error);
			WatchMemory::default()
		})
	})
}
