use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::Duration;

use tree::Stamp;

pub(crate) fn change_time(path: &Path) -> Option<Duration> {
	let metadata = fs::metadata(path).ok()?;
	duration(metadata.ctime(), metadata.ctime_nsec())
}

fn duration(second: i64, nanosecond: i64) -> Option<Duration> {
	Some(Duration::new(
		u64::try_from(second).ok()?,
		u32::try_from(nanosecond).ok()?,
	))
}

pub(crate) fn modification_time(path: &Path) -> Option<Duration> {
	let metadata = fs::metadata(path).ok()?;
	duration(metadata.mtime(), metadata.mtime_nsec())
}

pub(crate) fn modification_time_of(stamp: &Stamp) -> Option<Duration> {
	let [_, _, _, _, _, second, nanosecond, _] = stamp.number_list();
	duration(second.cast_signed(), nanosecond.cast_signed())
}
