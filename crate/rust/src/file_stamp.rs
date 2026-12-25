use std::fs::{self, Metadata};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use once::{Key, KeyEncoder};

const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FileStamp {
	changed: (i64, i64),
	device: u64,
	inode: u64,
	modified: (i64, i64),
	size: u64,
}

impl FileStamp {
	pub(crate) fn memo_name(&self, domain: &str, path: &Path) -> Key {
		let mut encoder = KeyEncoder::new(domain, VERSION);
		encoder.push_byte_list(path.as_os_str().as_bytes());
		for number in [self.device, self.inode, self.size] {
			encoder.push_byte_list(&number.to_le_bytes());
		}
		for (second, nanosecond) in [self.modified, self.changed] {
			encoder.push_byte_list(&second.to_le_bytes());
			encoder.push_byte_list(&nanosecond.to_le_bytes());
		}
		encoder.key()
	}

	pub(crate) fn of(metadata: &Metadata) -> Self {
		Self {
			changed: (metadata.ctime(), metadata.ctime_nsec()),
			device: metadata.dev(),
			inode: metadata.ino(),
			modified: (metadata.mtime(), metadata.mtime_nsec()),
			size: metadata.size(),
		}
	}

	pub(crate) fn of_path(path: &Path) -> Option<Self> {
		fs::symlink_metadata(path)
			.ok()
			.map(|metadata| Self::of(&metadata))
	}

	pub(crate) const fn size(&self) -> u64 {
		self.size
	}
}
