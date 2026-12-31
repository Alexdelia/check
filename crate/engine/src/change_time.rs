use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::Duration;

use jiff::Timestamp;

const CLOCK_STEP: Duration = Duration::from_millis(20);

pub(crate) fn is_changed_since(path: &Path, started: Timestamp) -> bool {
	let limit = started.saturating_sub(CLOCK_STEP).unwrap_or(started);
	path.ancestors()
		.find_map(|known| fs::symlink_metadata(known).ok())
		.and_then(|metadata| {
			let nanosecond = i32::try_from(metadata.ctime_nsec()).unwrap_or_default();
			Timestamp::new(metadata.ctime(), nanosecond).ok()
		})
		.is_none_or(|changed| changed >= limit)
}
