use std::sync::Arc;

use capture::LocalFuture;
use pipeline::StopSignal;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use proc::ReportRowHandle;

use crate::attempt::AttemptEnd;
use crate::carried::Carried;
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;

pub(crate) struct AttemptSeries<'run> {
	pub planned: &'run Arc<PlannedCheck>,
	pub ready: &'run ReadyCheck,
	pub row: Option<&'run ReportRowHandle<'run>>,
	pub run: &'run CheckRun<'run>,
	pub stop: &'run StopSignal,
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
						stop: self.stop,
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

	pub(crate) fn end(&self) -> LocalFuture<'_, CheckEnd> {
		Box::pin(async move {
			let mut carried = Carried::new(self.planned, self.ready, self.run.opened.listed);
			loop {
				match self.attempted(&carried).await {
					AttemptEnd::Again(again) => carried = carried.after(*again),
					AttemptEnd::Ended(end) => return carried.whole(*end),
				}
			}
		})
	}
}
