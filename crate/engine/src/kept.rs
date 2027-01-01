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
use crate::recorded::{RunTrace, keep_recorded};
use crate::shared_package::{moved_refusal, package_refusal};
use crate::stored::Keeping;
use crate::unkeyed_input::unkeyed_message;
use crate::writer::Writer;
use crate::writer_memory::WriterMemory;

enum Obstacle {
	Note(String),
	Told,
	Warning(String),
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
	trace: RunTrace,
	mut end: CheckEnd,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		if let Some(cause) = moved_refusal(job, execution).await {
			end.warning_list.push(Warning::new(not_stored(&cause)));
			return end;
		}
		match obstacle(job, execution, &judged) {
			Some(Obstacle::Note(text)) => end.note = Some(text),
			Some(Obstacle::Told) => {}
			Some(Obstacle::Warning(text)) => end.warning_list.push(Warning::new(text)),
			None => {
				let recorded = recorded(job, execution, &judged.judgment, trace).await;
				match recorded {
					Ok(None) => {
						let whole = keeping(job, judged.judgment);
						stored(job, move || whole.keep_whole()).await;
					}
					Ok(Some(text)) => end.warning_list.push(Warning::new(text)),
					Err(error) => job.run.warn_cache(&error),
				}
			}
		}
		share(job, execution, &end, None).await;
		end
	})
}

pub(crate) fn can_keep_part(job: &CheckJob<'_>, execution: &Execution<'_>) -> bool {
	let check = &job.planned.check;
	let is_kept = !check.recorded && check.cache != CacheRule::Never;
	is_kept && cargo_folder(check).is_none() && standing_obstacle(job, execution).is_none()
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
		.map(|path| Obstacle::Warning(unkeyed_message(path, &job.listing().get().tree)))
		.or_else(|| standing_obstacle(job, execution))
}

fn standing_obstacle(job: &CheckJob<'_>, execution: &Execution<'_>) -> Option<Obstacle> {
	if let Some(cause) = &job.ready.environment.uncompared {
		return Some(Obstacle::Note(not_stored(cause)));
	}
	if let Some(link) = &job.ready.unkeyed {
		return Some(Obstacle::Warning(format!(
			"{link} leads to a folder too large to compare: result not stored",
			link = link.display()
		)));
	}
	execution
		.prepared
		.blind_text
		.as_ref()
		.map(|_| Obstacle::Told)
}

pub(crate) fn storing_obstacle<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		match standing_obstacle(job, execution) {
			Some(Obstacle::Note(text) | Obstacle::Warning(text)) => Some(text),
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
	trace: RunTrace,
) -> LocalFuture<'call, io::Result<Option<String>>> {
	Box::pin(async move {
		let check = &job.planned.check;
		if !check.recorded || check.cache == CacheRule::Never {
			return Ok(None);
		}
		let outcome = if judgment.passed() {
			RecordedOutcome::Passed
		} else {
			RecordedOutcome::Failed
		};
		let recorded = keep_recorded(job, execution, trace?, outcome).await?;
		Ok(match recorded {
			RecordEnd::Kept => None,
			RecordEnd::LeftOut(cause) => Some(not_stored(&cause)),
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

fn stored<'call, Work>(job: &'call CheckJob<'call>, work: Work) -> LocalFuture<'call, ()>
where
	Work: FnOnce() -> io::Result<()> + Send + 'static,
{
	Box::pin(async move {
		let _: bool = is_stored(job, work).await;
	})
}
