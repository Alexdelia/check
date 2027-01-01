use std::fmt;

use sha1::Sha1;
use sha2::{Digest, Sha256};

const HEX_RADIX: u32 = 16;
const SHA1_SIZE: usize = 20;
const SHA256_SIZE: usize = 32;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ObjectFormat {
	#[default]
	Sha1,
	Sha256,
}

impl ObjectFormat {
	#[must_use]
	pub const fn size(self) -> usize {
		match self {
			Self::Sha1 => SHA1_SIZE,
			Self::Sha256 => SHA256_SIZE,
		}
	}
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ObjectId {
	byte_list: [u8; SHA256_SIZE],
	size: usize,
}

impl ObjectId {
	#[must_use]
	pub fn as_bytes(&self) -> &[u8] {
		self.byte_list.get(..self.size).unwrap_or(&self.byte_list)
	}

	#[must_use]
	pub const fn format(&self) -> ObjectFormat {
		if self.size == SHA1_SIZE {
			ObjectFormat::Sha1
		} else {
			ObjectFormat::Sha256
		}
	}

	pub(crate) fn from_digest(digest: &[u8]) -> Self {
		let mut byte_list = [0; SHA256_SIZE];
		for (slot, byte) in byte_list.iter_mut().zip(digest) {
			*slot = *byte;
		}
		Self {
			byte_list,
			size: digest.len(),
		}
	}

	pub(crate) fn is_of_nothing(&self) -> bool {
		*self == Self::of_blob(self.format(), b"")
	}

	#[must_use]
	pub fn is_zero(&self) -> bool {
		self.as_bytes().iter().all(|byte| *byte == 0)
	}

	#[must_use]
	pub fn of_blob(format: ObjectFormat, content: &[u8]) -> Self {
		Self::of_object(format, "blob", content)
	}

	#[must_use]
	pub(crate) fn of_commit(format: ObjectFormat, content: &[u8]) -> Self {
		Self::of_object(format, "commit", content)
	}

	#[must_use]
	pub(crate) fn of_empty_tree(format: ObjectFormat) -> Self {
		Self::of_object(format, "tree", &[])
	}

	fn of_object(format: ObjectFormat, kind: &str, content: &[u8]) -> Self {
		let header = format!("{kind} {size}\0", size = content.len());
		match format {
			ObjectFormat::Sha1 => Self::from_digest(&hashed::<Sha1>(&header, content)),
			ObjectFormat::Sha256 => Self::from_digest(&hashed::<Sha256>(&header, content)),
		}
	}

	#[must_use]
	pub fn parse(hex: &[u8]) -> Option<Self> {
		let (pair_list, rest) = hex.as_chunks::<2>();
		if !rest.is_empty() {
			return None;
		}
		let digest: Vec<u8> = pair_list
			.iter()
			.copied()
			.map(byte_of)
			.collect::<Option<_>>()?;
		matches!(digest.len(), SHA1_SIZE | SHA256_SIZE).then(|| Self::from_digest(&digest))
	}

	pub(crate) fn parse_list(line_list: &[u8]) -> Option<Vec<Self>> {
		line_list
			.split(|byte| *byte == b'\n')
			.filter(|line| !line.is_empty())
			.map(Self::parse)
			.collect()
	}
}

impl fmt::Debug for ObjectId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(self, f)
	}
}

impl fmt::Display for ObjectId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		self.as_bytes()
			.iter()
			.try_for_each(|byte| write!(f, "{byte:02x}"))
	}
}

fn byte_of(pair: [u8; 2]) -> Option<u8> {
	pair.into_iter().try_fold(0_u8, |byte, digit| {
		let value = char::from(digit).to_digit(HEX_RADIX)?;
		Some((byte << 4_u32) | u8::try_from(value).ok()?)
	})
}

fn hashed<D>(header: &str, content: &[u8]) -> Vec<u8>
where
	D: Digest,
{
	D::new()
		.chain_update(header)
		.chain_update(content)
		.finalize()
		.to_vec()
}
