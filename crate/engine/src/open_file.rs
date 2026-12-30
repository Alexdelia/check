use std::fs;
use std::io;
use std::sync::Arc;

use capture::LocalFuture;
use pipeline::{Budget, Grant};
use tokio::sync::Semaphore;

const LIMIT_FILE: &str = "/proc/self/limits";
const LIMIT_NAME: &str = "Max open files";
const PER_JOB: u32 = 6;
const SHARE_OF_JOB: u32 = 2;
const STANDING: u32 = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OpenFileShare {
	pub check_count: usize,
	pub job_count: u32,
}

impl OpenFileShare {
	pub(crate) fn of(limit: Option<u32>, wanted_job_count: u32) -> Self {
		let Some(spare) = limit.map(|known| known.saturating_sub(STANDING)) else {
			return Self {
				check_count: Semaphore::MAX_PERMITS,
				job_count: wanted_job_count.max(1),
			};
		};
		let most = spare
			.div_euclid(PER_JOB.saturating_mul(SHARE_OF_JOB))
			.max(1);
		let job_count = wanted_job_count.clamp(1, most);
		let rest = spare
			.saturating_sub(job_count.saturating_mul(PER_JOB))
			.max(1);
		Self {
			check_count: usize::try_from(rest)
				.unwrap_or(usize::MAX)
				.min(Semaphore::MAX_PERMITS),
			job_count,
		}
	}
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

#[must_use]
pub fn open_file_limit() -> Option<u32> {
	soft_limit(&fs::read_to_string(LIMIT_FILE).ok()?)
}

pub(crate) fn soft_limit(text: &str) -> Option<u32> {
	text.lines()
		.find_map(|line| line.strip_prefix(LIMIT_NAME))?
		.split_whitespace()
		.next()?
		.parse()
		.ok()
}
