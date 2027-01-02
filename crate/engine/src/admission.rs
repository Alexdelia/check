use std::io;
use std::path::Path;
use std::time::Duration;

use capture::LocalFuture;
use lockfile::{HeldLock, Waiter, locked};
use once::FlightLead;
use workspace::RepositoryFolder;

use crate::cargo_folder::{cargo_folder, is_cargo_lane};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::company::Visit;
use crate::patience::told_when_long;
use crate::slot_demand::SlotDemand;
use crate::slot_holding::SlotHolding;
use crate::workplace::{PlaceKind, Workplace};

const COMPANY_HOLDER: &str = "the checks that run now, to be judged alone";
const LANE_LIMIT: Duration = Duration::from_hours(24);

#[derive(Debug)]
pub(crate) struct Admission<'run> {
	pub lane_list: Vec<HeldLock>,
	pub lead: Option<FlightLead>,
	pub place: Workplace,
	pub slot: Option<SlotHolding>,
	pub visit: Visit<'run>,
}

impl Admission<'_> {
	pub(crate) fn held(&self) -> u32 {
		self.slot.as_ref().map_or(1, SlotHolding::held)
	}

	pub(crate) fn release(self) {
		drop(self.visit);
		drop(self.slot);
		drop(self.lane_list);
		drop(self.lead);
	}

	pub(crate) fn widened(&self, run: &CheckRun<'_>) -> u32 {
		self.slot
			.as_ref()
			.map_or(1, |holding| run.slot.widened(holding))
	}
}

fn lane<'call>(
	job: &'call CheckJob<'call>,
	name: &'call str,
	holder: &'call str,
) -> LocalFuture<'call, Option<HeldLock>> {
	Box::pin(async move {
		let path = job.run.opened.workspace.repository.lane(name);
		let is_first = job.run.lane_set.borrow_mut().insert(path.clone());
		let told_holder = || is_first.then(|| holder.to_owned());
		let error = match lock(job, &path, &told_holder).await {
			Ok(lock) => return Some(lock),
			Err(error) => error,
		};
		if job.is_stopped() {
			return None;
		}
		job.run.warn_cache(&error);
		let folder = job.run.private_folder().await.ok()?;
		let own = RepositoryFolder {
			path: folder.path().to_path_buf(),
			..job.run.opened.workspace.repository.clone()
		};
		lock(job, &own.lane(name), &told_holder).await.ok()
	})
}

pub(crate) fn lane_list<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, Vec<HeldLock>> {
	Box::pin(async move {
		let check = &job.planned.check;
		let mut lane_list = Vec::new();
		if let Some(name) = check.lane.as_ref().filter(|_| !is_cargo_lane(check)) {
			lane_list.extend(lane(job, name, &format!("the lane {name}")).await);
		}
		if let Some(folder) = cargo_folder(check) {
			let target = place
				.target
				.join(folder)
				.join(job.ready.environment.build_folder());
			let name = target_lane(&target);
			lane_list.extend(lane(job, &name, &target.display().to_string()).await);
		}
		lane_list
	})
}

fn lock<'call>(
	job: &'call CheckJob<'call>,
	path: &'call Path,
	holder: &'call dyn Fn() -> Option<String>,
) -> LocalFuture<'call, io::Result<HeldLock>> {
	Box::pin(async move {
		let waiter = Waiter {
			cancelled: &|| job.is_stopped(),
			clock: job.run.session.clock(),
		};
		patient(job, holder, locked(path, &waiter, LANE_LIMIT)).await
	})
}

pub(crate) fn patient<'call, T>(
	job: &'call CheckJob<'call>,
	holder: &'call dyn Fn() -> Option<String>,
	wait: LocalFuture<'call, T>,
) -> LocalFuture<'call, T>
where
	T: 'call,
{
	Box::pin(async move {
		let tell = || {
			let named = holder();
			if let Some(name) = &named {
				job.waits(name);
			}
			named.is_some()
		};
		told_when_long(job.run.session.clock(), &tell, wait).await
	})
}

pub(crate) fn slot<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<SlotHolding>> {
	Box::pin(async move {
		if job.is_file_unit() {
			return None;
		}
		let slot_holder =
			|| (job.run.executing.get() == 0).then(|| "a free processor slot".to_owned());
		let taken = job.run.slot.acquire(SlotDemand::of(&job.planned.check));
		match patient(job, &slot_holder, taken).await {
			Ok(holding) => Some(holding),
			Err(error) => {
				job.run.warn_cache(&error);
				None
			}
		}
	})
}

pub(crate) fn target_lane(target: &Path) -> String {
	format!("target {path}", path = target.display())
}

pub(crate) fn visit<'run>(
	job: &'run CheckJob<'run>,
	kind: PlaceKind,
) -> LocalFuture<'run, Visit<'run>> {
	let arrival = job
		.run
		.company(kind)
		.visit(job.attempt.is_alone, job.is_writer());
	patient(job, &|| Some(COMPANY_HOLDER.to_owned()), arrival)
}
