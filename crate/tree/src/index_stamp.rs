use std::fs::Metadata;
use std::os::unix::fs::MetadataExt as _;

const SIZE_OF_A_MULTIPLE_OF_4_GIB: u32 = 0x8000_0000;
const SMUDGED_SIZE: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct IndexStamp {
	pub changed: IndexTime,
	pub inode: u32,
	pub modified: IndexTime,
	pub size: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct IndexTime {
	pub nanosecond: u32,
	pub second: u32,
}

impl IndexStamp {
	pub(crate) fn is_smudged_form_of(&self, other: &Self) -> bool {
		self.size == SMUDGED_SIZE
			&& *self
				== Self {
					size: SMUDGED_SIZE,
					..*other
				}
	}

	pub(crate) fn of(metadata: &Metadata) -> Self {
		Self {
			changed: IndexTime {
				nanosecond: low(metadata.ctime_nsec().cast_unsigned()),
				second: low(metadata.ctime().cast_unsigned()),
			},
			inode: low(metadata.ino()),
			modified: IndexTime {
				nanosecond: low(metadata.mtime_nsec().cast_unsigned()),
				second: low(metadata.mtime().cast_unsigned()),
			},
			size: match low(metadata.size()) {
				0 if metadata.size() != 0 => SIZE_OF_A_MULTIPLE_OF_4_GIB,
				size => size,
			},
		}
	}
}

const fn low(value: u64) -> u32 {
	let [.., third, second, first, last] = value.to_be_bytes();
	u32::from_be_bytes([third, second, first, last])
}
