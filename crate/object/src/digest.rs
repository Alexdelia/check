use std::hash::{Hash as _, Hasher};

use once::ContentHash;

const BYTE_WIDTH: u32 = 8;
const LOW_HALF: u128 = 0xffff_ffff_ffff_ffff;

#[derive(Default)]
struct Caught(u128);

impl Hasher for Caught {
	fn finish(&self) -> u64 {
		Digest(self.0).short()
	}

	fn write(&mut self, bytes: &[u8]) {
		for byte in bytes {
			self.0 = self.0.rotate_left(BYTE_WIDTH) ^ u128::from(*byte);
		}
	}

	fn write_u128(&mut self, i: u128) {
		self.0 = i;
	}
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Digest(u128);

impl Digest {
	pub const BYTE_COUNT: usize = 16;

	#[must_use]
	pub const fn from_byte_array(byte_array: [u8; Self::BYTE_COUNT]) -> Self {
		Self(u128::from_le_bytes(byte_array))
	}

	#[must_use]
	pub fn of(byte_list: &[u8]) -> Self {
		let mut caught = Caught::default();
		ContentHash::of(byte_list).hash(&mut caught);
		Self(caught.0)
	}

	#[must_use]
	pub fn short(self) -> u64 {
		u64::try_from(self.0 & LOW_HALF).unwrap_or(u64::MAX)
	}

	#[must_use]
	pub const fn to_byte_array(self) -> [u8; Self::BYTE_COUNT] {
		self.0.to_le_bytes()
	}
}
