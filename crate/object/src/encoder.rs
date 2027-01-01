use crate::Digest;

#[derive(Debug, Default)]
pub struct Encoder {
	buffer: Vec<u8>,
}

impl Encoder {
	pub(crate) fn content(&self) -> &[u8] {
		&self.buffer
	}

	#[must_use]
	pub fn digest(&self) -> Digest {
		Digest::of(&self.buffer)
	}

	pub fn push_byte_list(&mut self, byte_list: &[u8]) {
		self.push_count(byte_list.len());
		self.buffer.extend_from_slice(byte_list);
	}

	pub fn push_count(&mut self, count: usize) {
		self.push_number(u64::try_from(count).unwrap_or(u64::MAX));
	}

	pub fn push_digest(&mut self, digest: Digest) {
		self.buffer.extend_from_slice(&digest.to_byte_array());
	}

	pub fn push_number(&mut self, number: u64) {
		self.buffer.extend_from_slice(&number.to_le_bytes());
	}

	pub(crate) fn push_small(&mut self, number: u32) {
		self.buffer.extend_from_slice(&number.to_le_bytes());
	}

	pub fn push_tag(&mut self, tag: u8) {
		self.buffer.push(tag);
	}

	pub fn restart(&mut self, domain: &str) {
		self.buffer.clear();
		self.push_byte_list(domain.as_bytes());
	}
}
