use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::LocalFuture;

use crate::attempt::AttemptEnd;
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::kept::share;
use crate::recorded::{OwnTrace, foreign_input};
use crate::renewal::renewed_at_once;
use crate::shared_package::{breakage, broken_end};
use crate::tracing::RunTrace;

const SOURCE_FOLDER: &str = "src";
const SOURCE_KIND: &str = "py";

pub(crate) fn foreign_end<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: &'call io::Result<RunTrace>,
) -> LocalFuture<'call, Option<AttemptEnd>> {
	Box::pin(async move {
		let place = &execution.admission.place;
		if !place.is_snapshot() {
			return None;
		}
		let Ok(RunTrace::Traced(known)) = trace else {
			if !job.ready.environment.follows_import {
				return None;
			}
			let next = job.attempt.unwatched(None);
			return Some(renewed_at_once(job, next, place.kind).await);
		};
		let end = match foreign_input(job, OwnTrace::of(execution, Arc::clone(known))).await {
			Ok(found) => foreign_breakage(&job.planned.check.name, &found?),
			Err(error) => CheckEnd::broken(format!("cannot compare what it used: {error}")),
		};
		share(job, execution, &end, None).await;
		Some(AttemptEnd::ended(end))
	})
}

fn foreign_breakage(check: &str, path: &Path) -> CheckEnd {
	let message = format!(
		"used {path} of the worktree, not of the commit",
		path = path.display()
	);
	broken_end(breakage(message, foreign_help(check, path)))
}

fn foreign_help(check: &str, path: &Path) -> String {
	if path.extension().is_none_or(|kind| kind != SOURCE_KIND) {
		return "write {root} where it names the worktree".to_owned();
	}
	let folder: PathBuf = if path.starts_with(SOURCE_FOLDER) {
		["{root}", SOURCE_FOLDER].iter().collect()
	} else {
		PathBuf::from("{root}")
	};
	format!(
		"[check.{check}] env = {{ PYTHONPATH = \"{folder}\" }}",
		folder = folder.display()
	)
}
