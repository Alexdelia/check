use std::io;

use capture::LocalFuture;
use plan::{RecordEnd, RecordedOutcome};
use setting::CacheRule;
use verdict::Judgment;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::recorded::{OwnTrace, keep_promise, keep_recorded};
use crate::ruling::Outcome;
use crate::stale_python::removed_stale;
use crate::storing_obstacle::{
	Obstacle, not_stored, own_change_warning, remembered_choice_warning, warned,
};
use crate::trace_report::FirstRun;
use crate::tracing::RunTrace;

fn confirmed<'run>(job: &'run CheckJob<'_>, outcome: Outcome) -> Option<&'run FirstRun> {
	let change = job.attempt.change.as_ref()?;
	change.is_confirmed_by(outcome).then_some(&change.first)
}

pub(crate) fn recorded<'call>(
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
			RunTrace::Traced(known) => {
				let stale_set = removed_stale(execution, &known).await?;
				if !stale_set.is_empty() {
					return Ok(Some(Obstacle::Moved(stale_set)));
				}
				OwnTrace::of(execution, known)
			}
			RunTrace::Refused | RunTrace::Unasked => {
				return promised(job, outcome, Obstacle::Told, false).await;
			}
			RunTrace::Without(warning) => match confirmed(job, end) {
				None => return promised(job, outcome, Obstacle::Warning(warning), true).await,
				Some(first) => match OwnTrace::of_first(first) {
					None => return Ok(Some(Obstacle::Told)),
					Some(known) => known,
				},
			},
		};
		let recorded = keep_recorded(job, own, outcome).await?;
		Ok(match recorded {
			RecordEnd::Kept => None,
			RecordEnd::LeftOut(cause) => {
				return promised(job, outcome, warned(not_stored(&cause)), true).await;
			}
			RecordEnd::Moved(path_set) => Some(Obstacle::Moved(path_set)),
			RecordEnd::OwnChange(path) => Some(Obstacle::Warning(own_change_warning(check, path))),
			RecordEnd::RememberedChoice(option) => Some(remembered_choice_warning(&option)),
		})
	})
}

fn promised<'call>(
	job: &'call CheckJob<'call>,
	outcome: RecordedOutcome,
	otherwise: Obstacle,
	was_traced: bool,
) -> LocalFuture<'call, io::Result<Option<Obstacle>>> {
	Box::pin(async move {
		let is_kept = keep_promise(job, outcome, was_traced).await?;
		Ok((!is_kept).then_some(otherwise))
	})
}
