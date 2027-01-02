use capture::LocalFuture;
use plan::PlanState;
use proc::ReportRowHandle;

use crate::attempt::AttemptEnd;
use crate::carried::Carried;
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;

pub(crate) struct AttemptSeries<'run> {
	pub row: Option<&'run ReportRowHandle<'run>>,
	pub run: &'run CheckRun<'run>,
}

impl AttemptSeries<'_> {
	fn attempted<'call>(&'call self, carried: &'call Carried) -> LocalFuture<'call, AttemptEnd> {
		Box::pin(async move {
			match &carried.planned.state {
				PlanState::Ready(ready) if !ready.run_list.is_empty() => {
					CheckJob {
						attempt: &carried.attempt,
						original: &carried.original,
						planned: &carried.planned,
						ready,
						row: self.row,
						run: self.run,
					}
					.attempted()
					.await
				}
				PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => {
					AttemptEnd::ended(CheckEnd::judged(&[]))
				}
			}
		})
	}

	pub(crate) fn end(&self, start: Carried) -> LocalFuture<'_, CheckEnd> {
		Box::pin(async move {
			let mut carried = start;
			loop {
				match self.attempted(&carried).await {
					AttemptEnd::Again(again) => carried = carried.after(*again),
					AttemptEnd::Ended(end) => return carried.whole(*end),
				}
			}
		})
	}
}
