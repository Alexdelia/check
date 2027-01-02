use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::LocalFuture;
use plan::{PlannedCheck, unheld_recorded};

use crate::attempt::{Attempt, AttemptEnd, UnheldFile};
use crate::check_end::{CheckEnd, Origin, Warning};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::execution::Execution;
use crate::recorded::{OwnTrace, unheld_used, unheld_wanted};
use crate::renewal::renewed_at_once;
use crate::ruling::Outcome;
use crate::tracing::RunTrace;

pub(crate) fn again_with_unheld<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: &'call io::Result<RunTrace>,
	outcome: Outcome,
) -> LocalFuture<'call, Option<AttemptEnd>> {
	Box::pin(async move {
		let place = &execution.admission.place;
		let Ok(RunTrace::Traced(known)) = trace else {
			return None;
		};
		if outcome == Outcome::Passed
			|| job.attempt.unheld == UnheldFile::Copied
			|| !place.is_snapshot()
		{
			return None;
		}
		let own = OwnTrace::of(execution, Arc::clone(known));
		let wanted: BTreeSet<PathBuf> = unheld_wanted(job, own).await.unwrap_or_default();
		if wanted.is_empty() {
			return None;
		}
		job.run.unheld.borrow_mut().extend(wanted);
		let next = Attempt {
			is_alone: true,
			unheld: UnheldFile::Copied,
			..job.attempt.clone()
		};
		Some(renewed_at_once(job, next, place.kind).await)
	})
}

pub(crate) fn run_warning<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: &'call io::Result<RunTrace>,
) -> LocalFuture<'call, Option<Warning>> {
	Box::pin(async move {
		let Ok(RunTrace::Traced(known)) = trace else {
			return None;
		};
		let own = OwnTrace::of(execution, Arc::clone(known));
		let used_list = unheld_used(job, own).await.ok()?;
		unheld_warning(&job.planned.check.name, &used_list)
	})
}

pub(crate) fn with_stored_warning(
	run: &CheckRun<'_>,
	planned: &PlannedCheck,
	mut end: CheckEnd,
) -> CheckEnd {
	if end.origin != Origin::Run {
		let found = unheld_recorded(planned, &run.opened.store, &run.opened.workspace);
		let used_list = found.unwrap_or_default();
		end.warning_list
			.extend(unheld_warning(&planned.check.name, &used_list));
	}
	end
}

pub(crate) fn unheld_warning(check: &str, used_list: &[PathBuf]) -> Option<Warning> {
	let (first, rest) = used_list.split_first()?;
	let path = first.display();
	let more = if rest.is_empty() {
		String::new()
	} else {
		format!(" +{count}", count = rest.len())
	};
	Some(Warning {
		help: Some(format!(
			"git check-ignore --verbose {path} names the line that hides it; \
			 made on each machine: [check.{check}] input = [\"{path}\"]"
		)),
		..Warning::new(format!(
			"{path} is ignored by git, the commit does not hold it{more}"
		))
	})
}
