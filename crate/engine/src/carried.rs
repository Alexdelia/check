use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use plan::{PlanState, PlannedCheck, ReadyCheck};

use crate::attempt::{Again, Attempt};
use crate::check_end::CheckEnd;
use crate::known_failure::with_stored_failure;

#[derive(Debug)]
pub(crate) struct Carried {
	pub attempt: Attempt,
	pub duration: Duration,
	pub original: Arc<PlannedCheck>,
	pub planned: Arc<PlannedCheck>,
}

impl Carried {
	pub(crate) fn after(self, again: Again) -> Self {
		Self {
			attempt: again.attempt,
			duration: self.duration.saturating_add(again.duration),
			planned: again.planned,
			..self
		}
	}

	pub(crate) fn new(planned: &Arc<PlannedCheck>, ready: &ReadyCheck, listed: Timestamp) -> Self {
		Self {
			attempt: Attempt {
				has_failed: !ready.failed_list.is_empty(),
				..Attempt::first(listed)
			},
			duration: Duration::ZERO,
			original: Arc::clone(planned),
			planned: Arc::clone(planned),
		}
	}

	pub(crate) fn whole(self, end: CheckEnd) -> CheckEnd {
		let duration = end.duration.saturating_add(self.duration);
		let whole = match &self.planned.state {
			PlanState::Ready(ready) => with_stored_failure(ready, &self.attempt.settled_set, end),
			PlanState::Blocked(_) | PlanState::Skipped(_) => end,
		};
		CheckEnd { duration, ..whole }
	}
}
