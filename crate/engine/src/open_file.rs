use std::io;
use std::sync::Arc;

use capture::LocalFuture;
use launcher::FileLimit;
use pipeline::{Budget, Grant};
use tokio::sync::Semaphore;
use trace::KEPT_FILE_COUNT;

const PER_JOB: u32 = 6;
const PER_TRACED_JOB: u32 = 12;
const SHARE_OF_JOB: u32 = 2;
const SHARE_OF_KEPT_FILE: usize = 4;
const STANDING: u32 = 28;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OpenFileShare {
	pub check_count: usize,
	pub job_count: u32,
	pub kept_file_count: usize,
}

impl OpenFileShare {
	pub(crate) fn of(
		file_limit: Option<FileLimit>,
		wanted_job_count: u32,
		is_traced: bool,
	) -> Self {
		let limit = file_limit.map(|known| u32::try_from(known.own).unwrap_or(u32::MAX));
		let Some(spare) = limit.map(|known| known.saturating_sub(STANDING)) else {
			let job_count = wanted_job_count.max(1);
			return Self {
				check_count: Semaphore::MAX_PERMITS,
				job_count,
				kept_file_count: most_kept(job_count),
			};
		};
		let per_job = if is_traced { PER_TRACED_JOB } else { PER_JOB };
		let most = spare
			.div_euclid(per_job.saturating_mul(SHARE_OF_JOB))
			.max(1);
		let job_count = wanted_job_count.clamp(1, most);
		let rest = spare.saturating_sub(job_count.saturating_mul(per_job));
		let rest_count = usize::try_from(rest).unwrap_or(usize::MAX);
		let kept_file_count = rest_count
			.div_euclid(SHARE_OF_KEPT_FILE)
			.min(most_kept(job_count));
		Self {
			check_count: rest_count
				.saturating_sub(kept_file_count)
				.clamp(1, Semaphore::MAX_PERMITS),
			job_count,
			kept_file_count,
		}
	}
}

fn most_kept(job_count: u32) -> usize {
	usize::try_from(job_count)
		.unwrap_or(usize::MAX)
		.saturating_mul(KEPT_FILE_COUNT)
}

pub(crate) struct OpenFileBudget(Arc<Semaphore>);

impl OpenFileBudget {
	pub(crate) fn new(check_count: usize) -> Self {
		Self(Arc::new(Semaphore::new(check_count)))
	}
}

impl Budget for OpenFileBudget {
	fn acquire(&self, _weight: u32) -> LocalFuture<'_, io::Result<Grant>> {
		Box::pin(async {
			let permit = Arc::clone(&self.0)
				.acquire_owned()
				.await
				.map_err(io::Error::other)?;
			Ok(Grant::holding_slots(permit, 0))
		})
	}
}
