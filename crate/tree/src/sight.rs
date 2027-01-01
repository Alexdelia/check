use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;

use crate::Stamp;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sight {
	pub device: u64,
	pub stamp: Stamp,
}

impl Sight {
	pub(crate) fn of(metadata: &Metadata) -> Self {
		Self {
			device: metadata.dev(),
			stamp: Stamp::of(metadata),
		}
	}
}
