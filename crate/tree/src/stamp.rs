use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const OLD_AFTER: Duration = Duration::from_millis(100);
const WHOLE_SECOND_OLD_AFTER: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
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
		let old_after = if self.changed.1 == 0 {
			WHOLE_SECOND_OLD_AFTER
		} else {
			OLD_AFTER
		};
		self.changed_at()
			.and_then(|changed| moment.duration_since(changed).ok())
			.is_some_and(|age| age >= old_after)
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
}
