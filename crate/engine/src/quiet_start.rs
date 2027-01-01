use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use capture::{LocalFuture, on_thread};
use tree::{Stamp, WorktreeListing};

use crate::attempt::FIRST;
use crate::check_job::CheckJob;
use crate::workplace::Workplace;

const LOOK_LIMIT: usize = 256;
const SETTLES_AFTER: Duration = Duration::from_millis(100);

pub(crate) fn quiet_start<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<()>> {
	Box::pin(async move {
		if !job.planned.check.recorded || place.is_snapshot() {
			return Ok(());
		}
		let clock = job.run.session.clock();
		let now = SystemTime::try_from(clock.now()).map_err(io::Error::other)?;
		let root: PathBuf = place.root.clone();
		let listing = job.listing();
		let is_young = job.attempt.number > FIRST
			|| on_thread(move || holds_a_young_file(listing.get(), &root, now)).await?;
		if is_young {
			clock.sleep(SETTLES_AFTER).await;
		}
		Ok(())
	})
}

pub(crate) fn holds_a_young_file(listing: &WorktreeListing, root: &Path, now: SystemTime) -> bool {
	listing
		.tree
		.iter()
		.zip(&listing.stamp_list)
		.filter(|(_, stamp)| stamp.is_none())
		.take(LOOK_LIMIT)
		.filter_map(|((path, _), _)| fs::symlink_metadata(root.join(path)).ok())
		.any(|metadata| !Stamp::of(&metadata).is_old_at(now))
}
