use capture::LocalFuture;
use verdict::JudgeEnd;

use crate::attempt::AttemptEnd;
use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::conclusion::Conclusion;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::kept::share;
use crate::known_failure::with_failure_list;
use crate::moved_end::unsure_end;
use crate::movement::Watch;
use crate::recorded::run_trace;
use crate::renewal::renewed_at_once;
use crate::shared_package::{broken_end, changed_package};
use crate::unit_flow::kept_ended;
use crate::untracked_input::untracked_warning;
use crate::verdict_end::{outcome, verdict_end};
use crate::writer_search::WriterSearch;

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
		if let Some(end) = package_end(job, execution).await {
			return AttemptEnd::ended(end);
		}
		let ended = job.run.session.clock().now();
		let end = warned_end(job, execution, &judged);
		let Some(outcome) = outcome(&judged.judgment, &end) else {
			return without_outcome(job, execution, &judged.judgment.end, end).await;
		};
		let movement = match Watch::of(job, execution).movement().await {
			Ok(movement) => movement,
			Err(error) => return AttemptEnd::ended(unsure_end(end, &error)),
		};
		let trace = run_trace(job, execution).await;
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
			end,
			ended,
			execution,
			job,
			judged,
			movement,
			outcome,
			trace,
			writer,
		}
		.ruled()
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
		if execution.is_watched(job) {
			let kind = execution.admission.place.kind;
			return renewed_at_once(job, job.attempt.unwatched(), kind).await;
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

fn warned_end(job: &CheckJob<'_>, execution: &Execution<'_>, judged: &Judged) -> CheckEnd {
	let mut end = verdict_end(job, execution, &judged.judgment);
	end.warning_list
		.extend(execution.prepared.blind_text.clone().map(Warning::new));
	end.warning_list.extend(untracked_warning(
		job.listing().get(),
		job.planned,
		job.ready,
	));
	let guessed = guessed_warning(job, &end);
	end.warning_list.extend(guessed);
	end
}
