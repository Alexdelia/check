use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::Digest;

pub type DigestMap<Value> = HashMap<Digest, Value, BuildHasherDefault<DigestHasher>>;

#[derive(Clone, Copy, Debug, Default)]
pub struct DigestHasher(Digest);

impl Hasher for DigestHasher {
	fn finish(&self) -> u64 {
		self.0.short()
	}

	fn write(&mut self, bytes: &[u8]) {
		self.0 = Digest::of(bytes);
	}

	fn write_u128(&mut self, i: u128) {
		self.0 = Digest::from_byte_array(i.to_le_bytes());
	}
}
