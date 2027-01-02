use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::LocalFuture;
use jiff::Timestamp;
use verdict::Subject;

use crate::attempt::{Attempt, AttemptEnd, TraceWish};
use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::compiled_source::kept_compiled;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::kept::{kept, kept_part, remembered_change, remembered_writer, share};
use crate::moved_end::{Cause, blamed_end, lost_end, restless_end, unproven_end};
use crate::movement::Movement;
use crate::proof::proof;
use crate::renewal::Renewal;
use crate::retrial::Retrial;
use crate::ruling::{Case, Outcome, Ruling, ruling};
use crate::trace_report::TraceRetry;
use crate::tracing::RunTrace;
use crate::unit_flow::kept_ended;
use crate::watch_learning::remembered_watch;
use crate::workplace::PlaceKind;
use crate::writer::Writer;

pub(crate) struct Conclusion<'run> {
	pub asked_another_repository: bool,
	pub can_prove: bool,
	pub end: CheckEnd,
	pub ended: Timestamp,
	pub execution: &'run Execution<'run>,
	pub job: &'run CheckJob<'run>,
	pub judged: Judged,
	pub movement: Movement,
	pub outcome: Outcome,
	pub retry: Option<Retrial>,
	pub trace: io::Result<RunTrace>,
	pub writer: Writer,
}

impl<'run> Conclusion<'run> {
	fn again(
		self,
		attempt: Attempt,
		doubtful_set: &BTreeSet<Subject>,
	) -> LocalFuture<'run, AttemptEnd> {
		let settled = self.judged.without(doubtful_set);
		let settling = attempt
			.clone()
			.settled_by(self.job.ready, &settled.judgment);
		Box::pin(async move {
			let is_kept = kept_part(self.job, self.execution, settled).await;
			let next = if is_kept { settling } else { attempt };
			Renewal {
				attempt: next,
				original: self.job.original,
				run: self.job.run,
			}
			.end()
			.await
		})
	}

	fn again_in_snapshot(self) -> LocalFuture<'run, AttemptEnd> {
		let next = Attempt {
			stirred_set: self.job.attempt.stirred_with(&self.movement),
			..self.job.attempt.in_snapshot()
		};
		let doubtful_set = self.doubtful_set();
		self.again(next, &doubtful_set)
	}

	fn blamed(self, path_set: BTreeSet<PathBuf>) -> LocalFuture<'run, AttemptEnd> {
		Box::pin(async move {
			self.job.run.unowned.borrow_mut().settle(&path_set);
			remembered_change(self.job, &self.movement, &path_set).await;
			let check = &self.job.planned.check;
			let own_set = &path_set & &self.writer.own_set;
			AttemptEnd::ended(if own_set.is_empty() {
				lost_end(check, self.end, &path_set)
			} else {
				blamed_end(check, self.end, &own_set)
			})
		})
	}

	fn counted(mut self, is_judged_again: bool) -> LocalFuture<'run, AttemptEnd> {
		Box::pin(async move {
			self.tell_change(is_judged_again);
			remembered_watch(self.job, self.execution, self.outcome).await;
			let slowness = self.slowness();
			self.end.warning_list.extend(slowness);
			remembered_writer(self.job, &self.movement, &self.writer).await;
			remembered_change(self.job, &self.movement, &BTreeSet::new()).await;
			if self.outcome == Outcome::Broken {
				kept_ended(self.job, self.execution).await;
				share(self.job, self.execution, &self.end, None).await;
				return AttemptEnd::ended(self.end);
			}
			if self.outcome == Outcome::Passed {
				kept_compiled(self.job, self.execution).await;
			}
			let next = self.next();
			let found = kept(self.job, self.execution, self.judged, self.trace, self.end).await;
			if found.moved_set.is_empty() {
				return AttemptEnd::ended(found.end);
			}
			if self.job.attempt.is_last() {
				let check = &self.job.planned.check;
				let end = restless_end(check, found.end, &found.moved_set, Cause::Unknown);
				return AttemptEnd::ended(end);
			}
			Renewal {
				attempt: next,
				original: self.job.original,
				run: self.job.run,
			}
			.end()
			.await
		})
	}

	fn doubtful_set(&self) -> BTreeSet<Subject> {
		if self.movement.unexplained_set().is_empty() {
			self.movement.doubtful_unit_set()
		} else {
			self.job.subject_set()
		}
	}

	const fn kind(&self) -> PlaceKind {
		self.execution.admission.place.kind
	}

	fn next(&self) -> Attempt {
		let after = self
			.job
			.attempt
			.after(self.kind(), &self.movement, &self.writer);
		let next = match &self.retry {
			Some(known) if known.wish == TraceRetry::Traced => Attempt {
				trace: TraceWish::Again,
				..after
			},
			Some(known) => after.unwatched(known.change.clone()),
			None => after,
		};
		if self.kind() == PlaceKind::Snapshot {
			return next;
		}
		Attempt {
			listed: self.ended,
			listing: Some(Arc::clone(&self.movement.listing)),
			..next
		}
	}

	fn proven(mut self, path_set: BTreeSet<PathBuf>) -> LocalFuture<'run, AttemptEnd> {
		Box::pin(async move {
			let found = proof(self.job, self.execution, &self.movement, &self.writer).await;
			if self.job.is_stopped() {
				return AttemptEnd::ended(self.job.stopped_end());
			}
			let Some(proof) = found else {
				return self.unstored(path_set).await;
			};
			let blamed_set = proof.blamed_set(&path_set);
			let unknown_set = proof.writer.unknown_set(&path_set);
			self.writer = proof.writer;
			if !blamed_set.is_empty() {
				self.blamed(blamed_set).await
			} else if unknown_set.is_empty() {
				self.counted(true).await
			} else {
				self.unstored(unknown_set).await
			}
		})
	}

	fn restless(self, path_set: &BTreeSet<PathBuf>) -> LocalFuture<'run, AttemptEnd> {
		let is_own = !path_set.is_empty() && path_set.is_subset(&self.writer.own_set);
		let cause = match (is_own, self.job.ready.reads_history) {
			(true, _) => Cause::Check,
			(false, true) => Cause::History,
			(false, false) => Cause::Unknown,
		};
		let end = restless_end(&self.job.planned.check, self.end, path_set, cause);
		Box::pin(async { AttemptEnd::ended(end) })
	}

	pub(crate) fn ruled(self) -> LocalFuture<'run, AttemptEnd> {
		if self.asked_another_repository {
			let whole_set = self.job.subject_set();
			let next = self.job.attempt.in_snapshot();
			return self.again(next, &whole_set);
		}
		let ready = self.job.ready;
		let knows_who_wrote =
			self.job.planned.check.recorded && matches!(self.trace, Ok(RunTrace::Traced(_)));
		let declared_set: BTreeSet<PathBuf> = ready
			.input_set
			.union(&ready.shared_set)
			.filter(|path| !knows_who_wrote && !self.job.planned.own_change_set().contains(*path))
			.cloned()
			.collect();
		let ruling = ruling(&Case {
			attempt: self.job.attempt,
			can_prove: self.can_prove,
			declared_set: &declared_set,
			kind: self.kind(),
			movement: &self.movement,
			outcome: self.outcome,
			retry: self.retry.as_ref().map(|known| known.wish),
			writer: &self.writer,
		});
		match ruling {
			Ruling::AgainInDoubt => {
				self.tell_change(true);
				let next = self.next();
				let doubtful_set = self.doubtful_set();
				self.again(next, &doubtful_set)
			}
			Ruling::AgainInSnapshot => self.again_in_snapshot(),
			Ruling::AgainUnwatched | Ruling::AgainWatched => {
				let next = Attempt {
					number: self.job.attempt.number,
					..self.next()
				};
				let whole_set = self.job.subject_set();
				self.again(next, &whole_set)
			}
			Ruling::AgainWhole => {
				self.tell_change(true);
				let next = self.next();
				let whole_set = self.job.subject_set();
				self.again(next, &whole_set)
			}
			Ruling::Blamed(path_set) => self.blamed(path_set),
			Ruling::Counted => self.counted(false),
			Ruling::Proof(path_set) => self.proven(path_set),
			Ruling::Restless(path_set) => self.restless(&path_set),
			Ruling::Unstored(path_set) => self.unstored(path_set),
		}
	}

	fn slowness(&self) -> Option<Warning> {
		let step = self.execution.step;
		let report = step.trace_report.borrow();
		report.slowness(self.outcome, step.stopwatch.spent())
	}

	fn tell_change(&self, is_judged_again: bool) {
		if self.kind() != PlaceKind::Snapshot && self.outcome == Outcome::Passed {
			self.job.run.unowned.borrow_mut().add(
				&self.movement.changed_set,
				&self.job.planned.check.name,
				is_judged_again,
			);
		}
	}

	fn unstored(self, path_set: BTreeSet<PathBuf>) -> LocalFuture<'run, AttemptEnd> {
		Box::pin(async move {
			self.job.run.unowned.borrow_mut().settle(&path_set);
			remembered_writer(self.job, &self.movement, &self.writer).await;
			AttemptEnd::ended(unproven_end(&self.job.planned.check, self.end, &path_set))
		})
	}
}
