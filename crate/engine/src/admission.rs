use std::io;
use std::path::Path;
use std::time::Duration;

use capture::LocalFuture;
use lockfile::{HeldLock, Waiter, locked};
use once::FlightLead;
use pipeline::{Budget as _, Grant};
use workspace::RepositoryFolder;

use crate::cargo_folder::{cargo_folder, is_cargo_lane};
use crate::check_job::CheckJob;
use crate::workplace::Workplace;

const LANE_LIMIT: Duration = Duration::from_hours(24);
const NOTICE_AFTER: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub(crate) struct Admission {
	pub grant: Option<Grant>,
	pub lane_list: Vec<HeldLock>,
	pub lead: Option<FlightLead>,
	pub place: Workplace,
}

impl Admission {
	pub(crate) fn held(&self) -> u32 {
		self.grant.as_ref().map_or(1, |grant| grant.held().max(1))
	}

	pub(crate) fn release(self) {
		drop(self.grant);
		drop(self.lane_list);
		drop(self.lead);
	}
}

pub(crate) fn grant<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<Grant>> {
	Box::pin(async move {
		if job.is_file_unit() {
			return None;
		}
		let wanted = job.planned.check.slot.unwrap_or(1).max(1);
		let slot_holder =
			|| (job.run.executing.get() == 0).then(|| "a free processor slot".to_owned());
		let share = || job.run.job_count.div_ceil(wanted).max(1);
		let taken: LocalFuture<'_, io::Result<Grant>> = Box::pin(async {
			let _turn = job.run.queue.acquire().await;
			if wanted == 1 {
				job.run.budget.acquire(1).await
			} else {
				job.run.budget.acquire_at_least(1, &share).await
			}
		});
		match patient(job, &slot_holder, taken).await {
			Ok(grant) => Some(grant),
			Err(error) => {
				job.run.warn_cache(&error);
				None
			}
		}
	})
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
		let own = RepositoryFolder {
			path: job.run.session.run_dir().to_path_buf(),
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
			let target = place.target.join(folder);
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

fn patient<'call, T>(
	job: &'call CheckJob<'call>,
	holder: &'call dyn Fn() -> Option<String>,
	mut wait: LocalFuture<'call, T>,
) -> LocalFuture<'call, T>
where
	T: 'call,
{
	Box::pin(async move {
		tokio::select! {
			biased;
			end = &mut wait => return end,
			() = job.run.session.clock().sleep(NOTICE_AFTER) => {}
		}
		if let Some(name) = holder() {
			job.waits(&name);
		}
		wait.await
	})
}

pub(crate) fn target_lane(target: &Path) -> String {
	format!("target {path}", path = target.display())
}
