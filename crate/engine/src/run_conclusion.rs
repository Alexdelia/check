use std::io;

use capture::LocalFuture;
use verdict::JudgeEnd;

use crate::attempt::AttemptEnd;
use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::conclusion::Conclusion;
use crate::denied_write::denied_end;
use crate::execution::Execution;
use crate::foreign_use::foreign_end;
use crate::judged::Judged;
use crate::kept::share;
use crate::known_failure::with_failure_list;
use crate::leftover_text::leftover_text;
use crate::moved_end::unsure_end;
use crate::movement::{Movement, Watch};
use crate::renewal::renewed_at_once;
use crate::retrial::{RunEnd, retrial};
use crate::ruling::Outcome;
use crate::shared_package::{broken_end, changed_package};
use crate::tracing::{RunTrace, run_trace};
use crate::unheld_use::{again_with_unheld, run_warning};
use crate::unit_flow::kept_ended;
use crate::untracked_input::untracked_warning;
use crate::verdict_end::{outcome, verdict_end};
use crate::writer::Writer;
use crate::writer_search::{WriterSearch, can_prove};

pub(crate) fn concluded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		if job.is_stopped() {
			return stopped(job, execution, &judged).await;
		}
		if let Some(refused) = refused_end(job, execution).await {
			return AttemptEnd::ended(refused);
		}
		let ended = job.run.session.clock().now();
		let mut end = warned_end(job, execution, &judged);
		let Some(outcome) = outcome(&judged.judgment, &end) else {
			return without_outcome(job, execution, &judged.judgment.end, end).await;
		};
		let whole_movement = match Watch::of(job, execution).movement().await {
			Ok(movement) => movement,
			Err(error) => return AttemptEnd::ended(unsure_end(end, &error)),
		};
		let trace = run_trace(job, execution).await;
		if let Some(copy_end) = copy_end(job, execution, &trace, outcome).await {
			return copy_end;
		}
		end.warning_list
			.extend(run_warning(job, execution, &trace).await);
		let run_end = RunEnd {
			is_over_limit: false,
			outcome,
			trace: Some(&trace),
		};
		let retry = retrial(job, execution, run_end);
		let movement = seen_movement(job, execution, whole_movement, &trace);
		let writer = match found_writer(job, execution, &movement, &trace).await {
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
			retry,
			trace,
			writer,
		}
		.ruled()
		.await
	})
}

fn copy_end<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: &'call io::Result<RunTrace>,
	outcome: Outcome,
) -> LocalFuture<'call, Option<AttemptEnd>> {
	Box::pin(async move {
		if let Some(foreign) = foreign_end(job, execution, trace).await {
			return Some(foreign);
		}
		again_with_unheld(job, execution, trace, outcome).await
	})
}

fn found_writer<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	movement: &'call Movement,
	trace: &'call io::Result<RunTrace>,
) -> LocalFuture<'call, io::Result<Writer>> {
	Box::pin(async move {
		WriterSearch {
			before_set: &job.attempt.changed_set,
			execution,
			job,
			known: &job.attempt.writer,
			movement,
			trace,
		}
		.writer()
		.await
	})
}

fn guessed_warning(job: &CheckJob<'_>, end: &CheckEnd) -> Option<Warning> {
	let name = job.ready.environment.guessed.as_ref()?;
	end.is_failure().then(|| Warning {
		help: Some("activate the one it needs, or name it .venv".to_owned()),
		message: format!("ran in {name}, the only environment found"),
		names_check: false,
	})
}

fn package_end<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<CheckEnd>> {
	Box::pin(async move {
		match changed_package(job, execution).await {
			Ok(found) => {
				let end = broken_end(found?);
				share(job, execution, &end, None).await;
				Some(end)
			}
			Err(error) => Some(CheckEnd::broken(format!(
				"cannot read the packages it used: {error}"
			))),
		}
	})
}

fn without_outcome<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judge_end: &'call JudgeEnd,
	end: CheckEnd,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		let end_of_run = RunEnd {
			is_over_limit: matches!(judge_end, JudgeEnd::TimedOut),
			outcome: Outcome::Broken,
			trace: None,
		};
		if let Some(known) = retrial(job, execution, end_of_run) {
			let kind = execution.admission.place.kind;
			return renewed_at_once(job, job.attempt.unwatched(known.change), kind).await;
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

fn refused_end<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<CheckEnd>> {
	Box::pin(async move {
		if let Some(package) = package_end(job, execution).await {
			return Some(package);
		}
		let denied = denied_end(job, execution)?;
		share(job, execution, &denied, None).await;
		Some(denied)
	})
}

fn stopped<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: &'call Judged,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		kept_ended(job, execution).await;
		AttemptEnd::ended(with_failure_list(
			&judged.judgment.failure_list(),
			job.stopped_end(),
		))
	})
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
	let guessed = guessed_warning(job, &end);
	end.warning_list.extend(guessed);
	end
}
