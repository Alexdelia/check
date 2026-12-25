use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Stamp {
	length: u64,
	nanosecond: i64,
	second: i64,
}

impl Stamp {
	pub(crate) fn of(metadata: &Metadata) -> Self {
		Self {
			length: metadata.len(),
			nanosecond: metadata.mtime_nsec(),
			second: metadata.mtime(),
		}
	}
}
