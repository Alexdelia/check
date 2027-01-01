use std::os::fd::{AsFd as _, BorrowedFd};
use std::path::Path;
use std::time::{Duration, SystemTime};

use rustix::fs::{Mode, OFlags, fstat, fstatfs, open};
use tree::Stamp;

const IN_MEMORY: u64 = 0x0102_1994;
const LOW_HALF: u64 = 0xFFFF_FFFF;
const ON_DISK_LIST: [u64; 7] = [
	0xF2F5_2010,
	0x2FC1_2FC1,
	0x5846_5342,
	0x794C_7630,
	0x9123_683E,
	0xCA45_1A4E,
	0xEF53,
];

pub(crate) type FileSystemLook = fn(BorrowedFd<'_>) -> FileSystem;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FileSystem {
	InMemory,
	OnDisk,
	Unknown,
}

impl FileSystem {
	pub(crate) fn has_written_back(
		self,
		stamp: &Stamp,
		now: SystemTime,
		distance: Duration,
	) -> bool {
		self == Self::OnDisk
			&& now
				.checked_sub(distance)
				.is_some_and(|moment| stamp.is_old_at(moment))
	}

	pub(crate) fn of(file: BorrowedFd<'_>) -> Self {
		fstatfs(file)
			.ok()
			.and_then(|found| u64::try_from(found.f_type).ok())
			.map_or(Self::Unknown, |number| Self::of_number(number & LOW_HALF))
	}

	pub(crate) fn of_number(number: u64) -> Self {
		if number == IN_MEMORY {
			Self::InMemory
		} else if ON_DISK_LIST.contains(&number) {
			Self::OnDisk
		} else {
			Self::Unknown
		}
	}

	pub(crate) fn tells_each_change(self, stamp: &Stamp, now: SystemTime) -> bool {
		self != Self::Unknown && stamp.is_old_at(now)
	}
}

pub(crate) fn file_system_at(path: &Path, device: u64, look: FileSystemLook) -> Option<FileSystem> {
	[OFlags::NOFOLLOW, OFlags::empty()]
		.into_iter()
		.filter_map(|flag| open(path, OFlags::PATH | OFlags::CLOEXEC | flag, Mode::empty()).ok())
		.find(|file| fstat(file).is_ok_and(|found| found.st_dev == device))
		.map(|file| look(file.as_fd()))
}
