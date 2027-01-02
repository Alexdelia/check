use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use once::Key;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use tokio::sync::OnceCell;
use tree::{Snapshot, WorktreeListing};
use workspace::{OWN_TARGET_FOLDER, Workspace};

use crate::admission::patient;
use crate::attempt::{Attempt, PlaceWish};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::free_place::free_snapshot;
use crate::judged_listing::JudgedListing;

const RETRY: Duration = Duration::from_millis(100);
const SNAPSHOT_HOLDER: &str = "a free copy of the files, other runs use them all";
const TARGET_FOLDER: &str = "target";

type Listed = (Timestamp, Arc<WorktreeListing>);

enum Busy {
	Failed(io::Error),
	Taken,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaceKind {
	Snapshot,
	StandIn,
	Worktree,
}

#[derive(Clone, Debug)]
pub(crate) struct Workplace {
	pub has_judged_repository: bool,
	pub kind: PlaceKind,
	pub listed: Timestamp,
	pub listing: JudgedListing,
	pub root: PathBuf,
	pub target: PathBuf,
}

#[derive(Debug, Default)]
pub(crate) struct PlaceChoice {
	disk: OnceCell<Option<Listed>>,
	has_judged_repository: OnceCell<bool>,
	snapshot: OnceCell<Arc<Snapshot>>,
}

impl PlaceChoice {
	fn disk<'call>(&'call self, job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<Listed>> {
		Box::pin(async move {
			if let Some(listing) = &job.attempt.listing {
				return Some((job.attempt.listed, Arc::clone(listing)));
			}
			self.disk
				.get_or_init(async || {
					let known = Arc::clone(&job.run.opened.workspace);
					let listed = job.run.session.clock().now();
					let listing = on_thread(move || known.disk().ok()).await.ok().flatten()?;
					Some((listed, Arc::new(listing)))
				})
				.await
				.clone()
		})
	}

	pub(crate) fn free<'call>(
		&'call self,
		job: &'call CheckJob<'call>,
	) -> LocalFuture<'call, io::Result<Option<Workplace>>> {
		Box::pin(async move {
			let workspace = &job.run.opened.workspace;
			if workspace.is_worktree() {
				return Ok(Some(Workplace::worktree(workspace, job.attempt)));
			}
			if job.attempt.wish == PlaceWish::Free
				&& let Some(place) = self.stand_in(job).await
			{
				return Ok(Some(place));
			}
			Ok(self
				.free_snapshot(job)
				.await?
				.map(|snapshot| Workplace::snapshot(&snapshot, job)))
		})
	}

	fn free_snapshot<'call>(
		&'call self,
		job: &'call CheckJob<'call>,
	) -> LocalFuture<'call, io::Result<Option<Arc<Snapshot>>>> {
		Box::pin(async move {
			let turn = self
				.snapshot
				.get_or_try_init(async || {
					let found = free_snapshot(job).await.map_err(Busy::Failed)?;
					found.map(Arc::new).ok_or(Busy::Taken)
				})
				.await;
			match turn {
				Ok(snapshot) => Ok(Some(Arc::clone(snapshot))),
				Err(Busy::Failed(error)) => Err(error),
				Err(Busy::Taken) => Ok(None),
			}
		})
	}

	fn has_judged_repository<'call>(
		&'call self,
		workspace: &'call Arc<Workspace>,
	) -> LocalFuture<'call, bool> {
		Box::pin(async move {
			*self
				.has_judged_repository
				.get_or_init(async || {
					let known = Arc::clone(workspace);
					on_thread(move || known.shows_judged_repository())
						.await
						.unwrap_or(false)
				})
				.await
		})
	}

	pub(crate) fn known_snapshot(&self, kind: PlaceKind) -> Option<Arc<Snapshot>> {
		self.snapshot
			.get()
			.filter(|_| kind == PlaceKind::Snapshot)
			.map(Arc::clone)
	}

	pub(crate) fn listing_after<'call>(
		&'call self,
		run: &'call CheckRun<'call>,
		kind: PlaceKind,
		ended: u64,
	) -> LocalFuture<'call, io::Result<Arc<WorktreeListing>>> {
		let known = Arc::clone(&run.opened.workspace);
		match self.known_snapshot(kind) {
			Some(snapshot) => run.snapshot_listing.after(ended, move || {
				let git = known
					.git
					.as_ref()
					.ok_or_else(|| io::Error::other("no git repository"))?;
				snapshot.listing(git).map_err(io::Error::other)
			}),
			None => run
				.disk
				.after(ended, move || known.disk().map_err(io::Error::other)),
		}
	}

	fn stand_in<'call>(
		&'call self,
		job: &'call CheckJob<'call>,
	) -> LocalFuture<'call, Option<Workplace>> {
		Box::pin(async move {
			let workspace = &job.run.opened.workspace;
			let has_judged_repository = self.has_judged_repository(workspace).await;
			if !has_judged_repository && job.ready.reads_history {
				return None;
			}
			let (listed, listing) = self.disk(job).await?;
			let known = Arc::clone(workspace);
			let planned = Arc::clone(job.planned);
			let disk = Arc::clone(&listing);
			let is_target = on_thread(move || holds_target(&known, &planned, &disk))
				.await
				.unwrap_or(false);
			is_target.then(|| Workplace {
				has_judged_repository,
				kind: PlaceKind::StandIn,
				listed,
				listing: JudgedListing::new(workspace, Some(listing)),
				root: workspace.root.clone(),
				target: workspace.root.join(OWN_TARGET_FOLDER),
			})
		})
	}

	pub(crate) fn wait_for_snapshot<'call>(
		&'call self,
		job: &'call CheckJob<'call>,
	) -> LocalFuture<'call, io::Result<()>> {
		let holder = || Some(SNAPSHOT_HOLDER.to_owned());
		let found = Box::pin(async {
			while self.free_snapshot(job).await?.is_none() {
				job.run.session.clock().sleep(RETRY).await;
			}
			Ok(())
		});
		Box::pin(async move { patient(job, &holder, found).await })
	}
}

impl Workplace {
	pub(crate) fn is_snapshot(&self) -> bool {
		self.kind == PlaceKind::Snapshot
	}

	fn snapshot(snapshot: &Snapshot, job: &CheckJob<'_>) -> Self {
		let root = snapshot.root().to_path_buf();
		Self {
			has_judged_repository: true,
			kind: PlaceKind::Snapshot,
			listed: job.attempt.listed,
			listing: job.listing(),
			target: root
				.parent()
				.unwrap_or_else(|| Path::new("/"))
				.join(TARGET_FOLDER),
			root,
		}
	}

	pub(crate) fn worktree(workspace: &Arc<Workspace>, attempt: &Attempt) -> Self {
		Self {
			has_judged_repository: true,
			kind: PlaceKind::Worktree,
			listed: attempt.listed,
			listing: JudgedListing::of(workspace, attempt),
			root: workspace.root.clone(),
			target: workspace.root.join(OWN_TARGET_FOLDER),
		}
	}
}

fn holds_same_key(ready: &ReadyCheck, key_list: &[Option<Key>]) -> bool {
	key_list.len() == ready.run_list.len()
		&& ready
			.run_list
			.iter()
			.zip(key_list)
			.all(|(unit, key)| *key == Some(unit.key))
}

fn holds_target(workspace: &Workspace, planned: &PlannedCheck, listing: &WorktreeListing) -> bool {
	let PlanState::Ready(ready) = &planned.state else {
		return false;
	};
	planned
		.key_list(&workspace.view_of(listing, &workspace.root))
		.is_ok_and(|key_list| holds_same_key(ready, &key_list))
}
