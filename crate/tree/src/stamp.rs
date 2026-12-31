use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{Statx, makedev};
use serde::{Deserialize, Serialize};

const OLD_AFTER: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Stamp {
	changed: (i64, i64),
	device: u64,
	inode: u64,
	mode: u32,
	modified: (i64, i64),
	size: u64,
}

impl Stamp {
	fn changed_at(&self) -> Option<SystemTime> {
		let (second, nanosecond) = self.changed;
		let distance = Duration::from_secs(second.unsigned_abs());
		let whole = if second.is_negative() {
			UNIX_EPOCH.checked_sub(distance)
		} else {
			UNIX_EPOCH.checked_add(distance)
		};
		whole?.checked_add(Duration::from_nanos(u64::try_from(nanosecond).ok()?))
	}

	#[must_use]
	pub fn is_old_at(&self, moment: SystemTime) -> bool {
		self.changed_at()
			.and_then(|changed| moment.duration_since(changed).ok())
			.is_some_and(|age| age >= OLD_AFTER)
	}

	#[must_use]
	pub fn is_same_but_for_change_time(&self, other: &Self) -> bool {
		*self
			== Self {
				changed: self.changed,
				..*other
			}
	}

	#[must_use]
	pub const fn is_same_file(&self, other: &Self) -> bool {
		self.device == other.device && self.inode == other.inode
	}

	#[must_use]
	pub fn of(metadata: &Metadata) -> Self {
		Self {
			changed: (metadata.ctime(), metadata.ctime_nsec()),
			device: metadata.dev(),
			inode: metadata.ino(),
			mode: metadata.mode(),
			modified: (metadata.mtime(), metadata.mtime_nsec()),
			size: metadata.size(),
		}
	}

	#[must_use]
	pub fn of_statx(found: &Statx) -> Self {
		Self {
			changed: (found.stx_ctime.tv_sec, i64::from(found.stx_ctime.tv_nsec)),
			device: makedev(found.stx_dev_major, found.stx_dev_minor),
			inode: found.stx_ino,
			mode: u32::from(found.stx_mode),
			modified: (found.stx_mtime.tv_sec, i64::from(found.stx_mtime.tv_nsec)),
			size: found.stx_size,
		}
	}
}
