use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use plan::{RecordEnd, RecordedOutcome};
use setting::CacheRule;
use verdict::{Judgment, SharedEnd, SharedState};

use crate::cargo_folder::cargo_folder;
use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::movement::Movement;
use crate::recorded::{OwnTrace, keep_recorded};
use crate::ruling::Outcome;
use crate::shared_package::{moved_refusal, package_refusal};
use crate::stored::Keeping;
use crate::trace_report::FirstRun;
use crate::tracing::RunTrace;
use crate::unkeyed_input::unkeyed_message;
use crate::writer::Writer;
use crate::writer_memory::WriterMemory;

const CHANGED_BY_THE_TRACE: &str = "it ran traced, and a program of it behaves otherwise then";

enum Obstacle {
	Note(String),
	Told,
	Warning(Warning),
}

fn confirmed<'run>(job: &'run CheckJob<'_>, outcome: Outcome) -> Option<&'run FirstRun> {
	let change = job.attempt.change.as_ref()?;
	change.is_confirmed_by(outcome).then_some(&change.first)
}

fn is_failure_of_a_watched_run(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	judgment: &Judgment,
) -> bool {
	execution.is_watched(job) && !judgment.failed_list.is_empty()
}

fn keeps_part(job: &CheckJob<'_>) -> bool {
	let check = &job.planned.check;
	!check.recorded && check.cache != CacheRule::Never
}

fn keeping(job: &CheckJob<'_>, judgment: Judgment) -> Keeping {
	Keeping {
		has_failed: job.attempt.has_failed,
		judgment,
		now: job.run.session.clock().now(),
		planned: Arc::clone(job.planned),
		store: job.run.opened.store.clone(),
	}
}

pub(crate) fn kept<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
	trace: io::Result<RunTrace>,
	mut end: CheckEnd,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		if let Some(cause) = moved_refusal(job, execution).await {
			end.warning_list.push(Warning::new(not_stored(&cause)));
			return end;
		}
		let found = match obstacle(job, execution, &judged) {
			None => recorded(job, execution, &judged.judgment, trace).await,
			known => Ok(known),
		};
		match found {
			Ok(None) => {
				let whole = keeping(job, judged.judgment);
				stored(job, move || whole.keep_whole()).await;
			}
			Ok(Some(Obstacle::Note(text))) => end.note = Some(text),
			Ok(Some(Obstacle::Told)) => {}
			Ok(Some(Obstacle::Warning(warning))) => end.warning_list.push(warning),
			Err(error) => job.run.warn_cache(&error),
		}
		share(job, execution, &end, None).await;
		end
	})
}

pub(crate) fn can_keep_part(job: &CheckJob<'_>, execution: &Execution<'_>) -> bool {
	keeps_part(job)
		&& cargo_folder(&job.planned.check).is_none()
		&& standing_obstacle(job, execution).is_none()
}

pub(crate) fn kept_part<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
) -> LocalFuture<'call, bool> {
	Box::pin(async move {
		let judgment = &judged.judgment;
		let is_empty = judgment.failed_list.is_empty() && judgment.passed_list.is_empty();
		if is_empty
			|| !keeps_part(job)
			|| is_failure_of_a_watched_run(job, execution, judgment)
			|| obstacle(job, execution, &judged).is_some()
			|| package_refusal(job, execution).await.is_some()
		{
			return false;
		}
		let part = keeping(job, judged.judgment);
		is_stored(job, move || part.keep_part()).await
	})
}

fn not_stored(cause: &str) -> String {
	format!("{cause}: result not stored")
}

fn obstacle(job: &CheckJob<'_>, execution: &Execution<'_>, judged: &Judged) -> Option<Obstacle> {
	judged
		.unkeyed_input_list
		.first()
		.map(|path| warned(unkeyed_message(path, &job.listing().get().tree)))
		.or_else(|| standing_obstacle(job, execution))
}

fn standing_obstacle(job: &CheckJob<'_>, execution: &Execution<'_>) -> Option<Obstacle> {
	if let Some(cause) = &job.ready.environment.uncompared {
		return Some(Obstacle::Note(not_stored(cause)));
	}
	if let Some(link) = &job.ready.unkeyed {
		return Some(warned(not_stored(&format!(
			"{link} leads to a folder too large to compare",
			link = link.display()
		))));
	}
	if execution.prepared.blind_text.is_some() {
		return Some(Obstacle::Told);
	}
	let is_changed_by_the_trace =
		execution.is_watched(job) && execution.step.trace_report.borrow().has_change();
	is_changed_by_the_trace.then(|| warned(not_stored(CHANGED_BY_THE_TRACE)))
}

pub(crate) fn storing_obstacle<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		match standing_obstacle(job, execution) {
			Some(Obstacle::Note(text)) => Some(text),
			Some(Obstacle::Warning(warning)) => Some(warning.message),
			Some(Obstacle::Told) => execution.prepared.blind_text.clone(),
			None => package_refusal(job, execution)
				.await
				.map(|cause| not_stored(&cause)),
		}
	})
}

fn recorded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judgment: &'call Judgment,
	trace: io::Result<RunTrace>,
) -> LocalFuture<'call, io::Result<Option<Obstacle>>> {
	Box::pin(async move {
		let check = &job.planned.check;
		if !check.recorded || check.cache == CacheRule::Never {
			return Ok(None);
		}
		let (outcome, end) = if judgment.passed() {
			(RecordedOutcome::Passed, Outcome::Passed)
		} else {
			(RecordedOutcome::Failed, Outcome::Failed)
		};
		let own = match trace? {
			RunTrace::Traced(known) => OwnTrace::of(execution, known),
			RunTrace::Refused | RunTrace::Unasked => return Ok(Some(Obstacle::Told)),
			RunTrace::Without(warning) => match confirmed(job, end) {
				None => return Ok(Some(Obstacle::Warning(warning))),
				Some(first) => match OwnTrace::of_first(first) {
					None => return Ok(Some(Obstacle::Told)),
					Some(known) => known,
				},
			},
		};
		let recorded = keep_recorded(job, own, outcome).await?;
		Ok(match recorded {
			RecordEnd::Kept => None,
			RecordEnd::LeftOut(cause) => Some(warned(not_stored(&cause))),
		})
	})
}

pub(crate) fn remembered_change<'call>(
	job: &'call CheckJob<'call>,
	movement: &'call Movement,
	path_set: &'call BTreeSet<PathBuf>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let known_set = job.planned.own_change_set();
		let still_set: BTreeSet<PathBuf> = known_set
			.iter()
			.filter(|path| !job.run.opened.is_forced || movement.written_set.contains(*path))
			.chain(path_set)
			.cloned()
			.collect();
		let Some(key) = job
			.planned
			.own_change_key()
			.filter(|_| still_set != *known_set)
		else {
			return;
		};
		let store = job.run.opened.store.clone();
		stored(job, move || store.keep_path_set(&key, &still_set)).await;
	})
}

pub(crate) fn remembered_writer<'call>(
	job: &'call CheckJob<'call>,
	movement: &'call Movement,
	writer: &'call Writer,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let known = &movement.memory;
		let still_replaced = known.replaced_set.intersection(&movement.written_set);
		let found_replaced = writer.replaced_set.intersection(&movement.touched_set);
		let memory = WriterMemory {
			folder_set: movement
				.stirred_set
				.iter()
				.filter(|folder| {
					known.folder_set.contains(*folder) || job.attempt.stirred_set.contains(*folder)
				})
				.cloned()
				.collect(),
			replaced_set: still_replaced.chain(found_replaced).cloned().collect(),
		};
		let is_forced = job.run.opened.is_forced;
		if memory == *known && !is_forced {
			return;
		}
		let store = job.run.opened.store.clone();
		let identity = job.ready.identity;
		stored(job, move || memory.keep(&store, &identity)).await;
	})
}

pub(crate) fn share<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	end: &'call CheckEnd,
	limit: Option<Duration>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		if execution.prepared.blind_text.is_some() {
			return;
		}
		let state = match &end.verdict {
			Verdict::Broken(breakage) => SharedState::Broken(breakage.message.clone()),
			Verdict::Failed => SharedState::Failed,
			Verdict::Passed => SharedState::Passed,
			Verdict::NotRun(_) | Verdict::Skipped(_) => return,
		};
		let shared = SharedEnd {
			ended: job.run.session.clock().now(),
			finding_list: end.finding_list.clone(),
			left_out: end.left_out,
			limit,
			state,
			text: end.text.clone(),
		};
		let store = job.run.opened.store.clone();
		let flight = job.ready.flight();
		stored(job, move || store.keep_end(&flight, &shared)).await;
	})
}

fn is_stored<'call, Work>(job: &'call CheckJob<'call>, work: Work) -> LocalFuture<'call, bool>
where
	Work: FnOnce() -> io::Result<()> + Send + 'static,
{
	Box::pin(async move {
		let written = on_thread(work).await.flatten();
		if let Err(error) = &written {
			job.run.warn_cache(error);
		}
		written.is_ok()
	})
}

pub(crate) fn stored<'call, Work>(job: &'call CheckJob<'call>, work: Work) -> LocalFuture<'call, ()>
where
	Work: FnOnce() -> io::Result<()> + Send + 'static,
{
	Box::pin(async move {
		let _: bool = is_stored(job, work).await;
	})
}

const fn warned(text: String) -> Obstacle {
	Obstacle::Warning(Warning::new(text))
}
