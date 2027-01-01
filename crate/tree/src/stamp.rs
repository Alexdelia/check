use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{Statx, makedev};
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
	pub const NUMBER_COUNT: usize = 8;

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
	pub const fn device(&self) -> u64 {
		self.device
	}

	#[must_use]
	pub const fn is_empty(&self) -> bool {
		self.size == 0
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
	pub const fn is_same_file(&self, other: &Self) -> bool {
		self.device == other.device && self.inode == other.inode
	}

	#[must_use]
	pub const fn mode(&self) -> u32 {
		self.mode
	}

	#[must_use]
	pub fn number_list(&self) -> [u64; Self::NUMBER_COUNT] {
		[
			self.changed.0.cast_unsigned(),
			self.changed.1.cast_unsigned(),
			self.device,
			self.inode,
			u64::from(self.mode),
			self.modified.0.cast_unsigned(),
			self.modified.1.cast_unsigned(),
			self.size,
		]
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
	pub fn of_number_list(number_list: [u64; Self::NUMBER_COUNT]) -> Option<Self> {
		let [
			changed_second,
			changed_nanosecond,
			device,
			inode,
			mode,
			modified_second,
			modified_nanosecond,
			size,
		] = number_list;
		Some(Self {
			changed: (
				changed_second.cast_signed(),
				changed_nanosecond.cast_signed(),
			),
			device,
			inode,
			mode: u32::try_from(mode).ok()?,
			modified: (
				modified_second.cast_signed(),
				modified_nanosecond.cast_signed(),
			),
			size,
		})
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
