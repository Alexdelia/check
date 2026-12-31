use std::io;

use capture::LocalFuture;
use verdict::JudgeEnd;

use crate::attempt::{AttemptEnd, TraceWish};
use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::conclusion::Conclusion;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::kept::share;
use crate::known_failure::with_failure_list;
use crate::leftover_text::leftover_text;
use crate::moved_end::unsure_end;
use crate::movement::{Movement, Watch};
use crate::renewal::renewed_at_once;
use crate::ruling::Outcome;
use crate::trace_report::TraceRetry;
use crate::tracing::{RunTrace, run_trace};
use crate::unit_flow::kept_ended;
use crate::untracked_input::untracked_warning;
use crate::verdict_end::{outcome, verdict_end};
use crate::writer_search::{WriterSearch, can_prove};

pub(crate) fn concluded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		if job.is_stopped() {
			kept_ended(job, execution).await;
			return AttemptEnd::ended(with_failure_list(
				&judged.judgment.failure_list(),
				job.stopped_end(),
			));
		}
		let ended = job.run.session.clock().now();
		let end = warned_end(job, execution, &judged);
		let Some(outcome) = outcome(&judged.judgment, &end) else {
			return without_outcome(job, execution, &judged.judgment.end, end).await;
		};
		let whole_movement = match Watch::of(job, execution).movement().await {
			Ok(movement) => movement,
			Err(error) => return AttemptEnd::ended(unsure_end(end, &error)),
		};
		let trace = run_trace(job, execution).await;
		let movement = seen_movement(job, execution, whole_movement, &trace);
		let found = WriterSearch {
			before_set: &job.attempt.changed_set,
			execution,
			job,
			known: &job.attempt.writer,
			movement: &movement,
			trace: &trace,
		}
		.writer()
		.await;
		let writer = match found {
			Ok(writer) => writer,
			Err(error) => return AttemptEnd::ended(unsure_end(end, &error)),
		};
		Conclusion {
			can_prove: can_prove(job, execution, &movement).await,
			end,
			ended,
			execution,
			job,
			judged,
			movement,
			outcome,
			retry: trace_retry(job, execution, outcome),
			trace,
			writer,
		}
		.ruled()
		.await
	})
}

fn without_outcome<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judge_end: &'call JudgeEnd,
	end: CheckEnd,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		if trace_retry(job, execution, Outcome::Broken).is_some() {
			let kind = execution.admission.place.kind;
			let change = execution.step.trace_report.borrow().change();
			return renewed_at_once(job, job.attempt.unwatched(change), kind).await;
		}
		kept_ended(job, execution).await;
		match judge_end {
			JudgeEnd::Broken(_) | JudgeEnd::Judged => share(job, execution, &end, None).await,
			JudgeEnd::Stopped => {}
			JudgeEnd::TimedOut => {
				share(job, execution, &end, Some(execution.step.stopwatch.limit())).await;
			}
		}
		AttemptEnd::ended(end)
	})
}

fn seen_movement(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	whole: Movement,
	trace: &io::Result<RunTrace>,
) -> Movement {
	match trace {
		Ok(RunTrace::Traced(known)) if job.planned.check.recorded => {
			whole.seen_in(&execution.admission.place.root, known)
		}
		Ok(_) | Err(_) => whole,
	}
}

fn trace_retry(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	outcome: Outcome,
) -> Option<TraceRetry> {
	if execution.is_watched(job) {
		return (outcome != Outcome::Passed).then_some(TraceRetry::Untraced);
	}
	execution
		.step
		.trace_report
		.borrow()
		.retry(outcome, job.attempt.trace == TraceWish::Again)
}

fn warned_end(job: &CheckJob<'_>, execution: &Execution<'_>, judged: &Judged) -> CheckEnd {
	let mut end = verdict_end(job, execution, &judged.judgment);
	end.warning_list
		.extend(execution.prepared.blind_text.clone().map(Warning::new));
	end.warning_list
		.extend(leftover_text(&execution.step.leftover_list.borrow()).map(Warning::new));
	end.warning_list.extend(untracked_warning(
		job.listing().get(),
		job.planned,
		job.ready,
	));
	end
}
