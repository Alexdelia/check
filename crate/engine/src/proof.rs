use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use capture::LocalFuture;

use crate::attempt::{Attempt, TraceWish};
use crate::check_end::Verdict;
use crate::check_job::CheckJob;
use crate::execution::{Execution, prepared, step_lane, tell_start};
use crate::judged::judged;
use crate::movement::{Movement, Watch};
use crate::stopwatch::{Stopwatch, TimeLimit};
use crate::tracing::run_trace;
use crate::unit_flow::UnitFlow;
use crate::verdict_end::verdict_end;
use crate::writer::Writer;
use crate::writer_search::WriterSearch;

const LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub(crate) struct Proof {
	pub changed_set: BTreeSet<PathBuf>,
	pub writer: Writer,
}

impl Proof {
	pub(crate) fn blamed_set(&self, path_set: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
		path_set
			.union(&self.changed_set)
			.filter(|path| {
				self.writer.own_set.contains(*path) || self.writer.lost_set.contains(*path)
			})
			.cloned()
			.collect()
	}
}

pub(crate) fn proof<'call>(
	job: &'call CheckJob<'call>,
	passed: &'call Execution<'call>,
	movement: &'call Movement,
	known: &'call Writer,
) -> LocalFuture<'call, Option<Proof>> {
	Box::pin(async move {
		if passed.step.stopwatch.spent() > LIMIT {
			return None;
		}
		let attempt = Attempt {
			changed_set: &job.attempt.changed_set | &movement.changed_set,
			..job.attempt.clone()
		};
		let watched_job = CheckJob {
			attempt: &attempt,
			..*job
		};
		watched(&watched_job, passed, known).await.ok()
	})
}

fn watched<'call>(
	job: &'call CheckJob<'call>,
	passed: &'call Execution<'call>,
	known: &'call Writer,
) -> LocalFuture<'call, io::Result<Proof>> {
	Box::pin(async move {
		let prepared = prepared(job, passed.admission, TraceWish::Proof).await?;
		tell_start(job, passed.admission);
		let stopwatch = Stopwatch::new(job.run.session.clock(), TimeLimit::Whole(LIMIT));
		let step = step_lane(job, passed.admission, &prepared, &stopwatch);
		let found = observed(
			job,
			&Execution {
				flow: &UnitFlow::new(),
				prepared: &prepared,
				step: &step,
				..*passed
			},
			known,
		)
		.await;
		passed
			.step
			.record_list
			.borrow_mut()
			.append(&mut step.record_list.borrow_mut());
		found
	})
}

fn observed<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	known: &'call Writer,
) -> LocalFuture<'call, io::Result<Proof>> {
	Box::pin(async move {
		let judged = judged(job, execution).await;
		let movement = Watch::of(job, execution).movement().await?;
		let trace = run_trace(job, execution).await;
		let found = WriterSearch {
			before_set: &job.attempt.changed_set,
			execution,
			job,
			known,
			movement: &movement,
			trace: &trace,
		}
		.writer()
		.await?;
		let has_passed = verdict_end(job, execution, &judged.judgment).verdict == Verdict::Passed;
		let foreign_set = if has_passed && movement.is_quiet() {
			found.foreign_set
		} else {
			known.foreign_set.clone()
		};
		Ok(Proof {
			changed_set: movement.unexplained_set(),
			writer: Writer {
				foreign_set,
				..found
			},
		})
	})
}
