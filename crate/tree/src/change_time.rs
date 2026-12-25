use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

const INDEX_SECOND_MODULUS: i64 = 1 << 32_u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ChangeTime {
	nanosecond: i64,
	second: i64,
}

impl ChangeTime {
	pub(crate) fn of(path: &Path) -> Option<Self> {
		let metadata = fs::symlink_metadata(path).ok()?;
		Some(Self {
			nanosecond: metadata.ctime_nsec(),
			second: metadata.ctime().rem_euclid(INDEX_SECOND_MODULUS),
		})
	}

	pub(crate) fn parse(text: &[u8]) -> Option<Self> {
		let (second, nanosecond) = str::from_utf8(text).ok()?.split_once(':')?;
		Some(Self {
			nanosecond: nanosecond.parse().ok()?,
			second: second.parse().ok()?,
		})
	}
}
