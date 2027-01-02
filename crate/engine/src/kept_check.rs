use std::io;
use std::sync::Arc;

use capture::LocalFuture;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use setting::Kind;
use tree::WorktreeListing;

use crate::attempt::{Attempt, AttemptEnd};
use crate::carried::Carried;
use crate::check_end::{CheckEnd, Origin, Verdict};
use crate::check_run::CheckRun;
use crate::renewal::Renewal;
use crate::workplace::PlaceKind;

pub(crate) enum KeptTurn {
	Ended(Box<CheckEnd>),
	Holds,
	Open(Box<Carried>),
}

#[derive(Clone)]
pub(crate) struct ListingOfNow {
	is_moved: bool,
	listed: jiff::Timestamp,
	listing: Arc<WorktreeListing>,
}

impl ListingOfNow {
	pub(crate) fn of<'call>(run: &'call CheckRun<'call>) -> LocalFuture<'call, io::Result<Self>> {
		Box::pin(async move {
			let listed = run.session.clock().now();
			let asked = run.ticket();
			let listing = run
				.place
				.listing_after(run, PlaceKind::Worktree, asked)
				.await?;
			let before = &run.opened.workspace.listing.tree;
			let is_moved = listing.tree.difference(before).into_iter().next().is_some();
			Ok(Self {
				is_moved,
				listed,
				listing,
			})
		})
	}

	pub(crate) fn turn<'call>(
		&'call self,
		run: &'call CheckRun<'call>,
		planned: &'call Arc<PlannedCheck>,
	) -> LocalFuture<'call, KeptTurn> {
		Box::pin(async move {
			let PlanState::Ready(ready) = &planned.state else {
				return KeptTurn::Holds;
			};
			if !self.is_moved && !reads_unlisted(planned, ready) {
				return KeptTurn::Holds;
			}
			let attempt = Attempt {
				is_renewed: true,
				listing: Some(Arc::clone(&self.listing)),
				..Attempt::first(self.listed)
			};
			let end = Renewal {
				attempt,
				original: planned,
				run,
			}
			.end()
			.await;
			match end {
				AttemptEnd::Again(again) if is_open(&again.planned) => {
					let start = Carried::new(planned, ready, self.listed);
					KeptTurn::Open(Box::new(start.after(*again)))
				}
				AttemptEnd::Again(_) => KeptTurn::Holds,
				AttemptEnd::Ended(ended) => KeptTurn::Ended(ended),
			}
		})
	}
}

pub(crate) fn can_be_asked_again(run: &CheckRun<'_>, end: &CheckEnd) -> bool {
	run.opened.workspace.is_worktree()
		&& end.origin == Origin::Stored
		&& end.verdict == Verdict::Passed
		&& run.opened.check_list.iter().any(|planned| {
			is_open(planned) && matches!(planned.check.kind, Kind::Command(_) | Kind::Test(_))
		})
}

pub(crate) fn is_open(planned: &PlannedCheck) -> bool {
	matches!(&planned.state, PlanState::Ready(ready) if !ready.run_list.is_empty())
}

const fn reads_unlisted(planned: &PlannedCheck, ready: &ReadyCheck) -> bool {
	planned.check.recorded || !ready.ignored_list.is_empty()
}
