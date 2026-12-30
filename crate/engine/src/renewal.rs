use std::io;
use std::sync::Arc;
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use plan::{PlanState, PlannedCheck, RenewalRequest};
use tree::WorktreeListing;
use verdict::VerdictStore;

use crate::attempt::{Again, Attempt, AttemptEnd};
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::input_stamp::InputStamp;
use crate::judged_listing::JudgedListing;
use crate::workplace::{PlaceKind, Workplace};

pub(crate) struct Renewal<'run> {
	pub attempt: Attempt,
	pub original: &'run Arc<PlannedCheck>,
	pub run: &'run CheckRun<'run>,
}

impl<'run> Renewal<'run> {
	pub(crate) fn end(self) -> LocalFuture<'run, AttemptEnd> {
		Box::pin(async move {
			let opened = self.run.opened;
			let workspace = Arc::clone(&opened.workspace);
			let listing = JudgedListing::of(&workspace, &self.attempt);
			let original = Arc::clone(self.original);
			let store = opened.store.clone();
			let trusted_set = opened.is_forced.then(|| self.attempt.settled_set.clone());
			let now = self.run.session.clock().now();
			let next = on_thread(move || {
				let before = workspace.view();
				let view = if workspace.is_worktree() {
					workspace.view_of(listing.get(), &workspace.root)
				} else {
					before
				};
				let next = original.renewed(&RenewalRequest {
					before: &workspace.listing.tree,
					now,
					store: Some(&store),
					subject_set: &original.subject_set(&before)?,
					trusted_set: trusted_set.as_ref(),
					view: &view,
				})?;
				let remembered = begun(&next, &store, now);
				Ok((next, remembered))
			})
			.await
			.flatten();
			let (planned, remembered) = match next {
				Ok(found) => found,
				Err(error) => return unreadable(&error),
			};
			if let Err(error) = remembered {
				self.run.warn_cache(&error);
			}
			AttemptEnd::Again(Box::new(Again {
				attempt: Attempt {
					has_failed: self.attempt.has_failed || has_stored_failure(&planned),
					..self.attempt
				},
				duration: Duration::ZERO,
				planned: Arc::new(planned),
			}))
		})
	}
}

fn begun(planned: &PlannedCheck, store: &VerdictStore, now: Timestamp) -> io::Result<()> {
	match &planned.state {
		PlanState::Ready(ready) => ready.outside.begin(store, now),
		PlanState::Blocked(_) | PlanState::Skipped(_) => Ok(()),
	}
}

fn has_stored_failure(planned: &PlannedCheck) -> bool {
	match &planned.state {
		PlanState::Ready(ready) => !ready.failed_list.is_empty(),
		PlanState::Blocked(_) | PlanState::Skipped(_) => false,
	}
}

pub(crate) fn is_outdated(job: &CheckJob<'_>, place: &Workplace, stamp: &InputStamp) -> bool {
	!place.is_snapshot() && !job.attempt.is_renewed && stamp.is_newer_than(place.listed)
}

fn listing_of_now<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<(Timestamp, Arc<WorktreeListing>)>> {
	Box::pin(async move {
		let listed = job.run.session.clock().now();
		let asked = job.run.ticket();
		let listing = job
			.run
			.place
			.listing_after(job.run, PlaceKind::Worktree, asked)
			.await?;
		Ok((listed, listing))
	})
}

pub(crate) fn renewed_at_once<'call>(
	job: &'call CheckJob<'call>,
	attempt: Attempt,
	kind: PlaceKind,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		if kind == PlaceKind::StandIn {
			return AttemptEnd::Again(Box::new(Again {
				attempt: attempt.in_snapshot(),
				duration: Duration::ZERO,
				planned: Arc::clone(job.planned),
			}));
		}
		let (listed, listing) = match listing_of_now(job).await {
			Ok(found) => found,
			Err(error) => return unreadable(&error),
		};
		Renewal {
			attempt: Attempt {
				is_renewed: true,
				listed,
				listing: Some(listing),
				..attempt
			},
			original: job.original,
			run: job.run,
		}
		.end()
		.await
	})
}

fn unreadable(error: &io::Error) -> AttemptEnd {
	AttemptEnd::ended(CheckEnd::broken(format!(
		"cannot read the files again: {error}"
	)))
}
