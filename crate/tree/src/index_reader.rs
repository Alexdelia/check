use crate::index_stamp::IndexTime;

const CONTINUED_BIT: u8 = 0x80;
const EXTENSION_NAME_SIZE: usize = 4;
const OFFSET_BASE: usize = 0x80;

#[derive(Debug)]
pub(crate) struct IndexReader<'byte> {
	rest: &'byte [u8],
	size: usize,
}

impl<'byte> IndexReader<'byte> {
	pub(crate) fn has_only_known_extension(&mut self, trailer: usize) -> bool {
		while self.rest.len() > trailer {
			if self.optional_extension().is_none() {
				return false;
			}
		}
		self.rest.len() == trailer
	}

	pub(crate) const fn new(byte_list: &'byte [u8]) -> Self {
		Self {
			rest: byte_list,
			size: byte_list.len(),
		}
	}

	pub(crate) fn number(&mut self) -> Option<u32> {
		self.take(4)?.try_into().ok().map(u32::from_be_bytes)
	}

	pub(crate) fn offset(&mut self) -> Option<usize> {
		let mut byte = self.single()?;
		let mut offset = usize::from(byte & !CONTINUED_BIT);
		while byte & CONTINUED_BIT != 0 {
			byte = self.single()?;
			offset = offset
				.checked_add(1)?
				.checked_mul(OFFSET_BASE)?
				.checked_add(usize::from(byte & !CONTINUED_BIT))?;
		}
		Some(offset)
	}

	fn optional_extension(&mut self) -> Option<&'byte [u8]> {
		let name = self.take(EXTENSION_NAME_SIZE)?;
		let is_optional = name.first()?.is_ascii_uppercase();
		let size = usize::try_from(self.number()?).ok()?;
		self.take(size).filter(|_| is_optional)
	}

	pub(crate) const fn position(&self) -> usize {
		self.size.saturating_sub(self.rest.len())
	}

	pub(crate) fn short(&mut self) -> Option<u16> {
		self.take(2)?.try_into().ok().map(u16::from_be_bytes)
	}

	fn single(&mut self) -> Option<u8> {
		self.take(1)?.first().copied()
	}

	pub(crate) fn take(&mut self, count: usize) -> Option<&'byte [u8]> {
		let (taken, rest) = self.rest.split_at_checked(count)?;
		self.rest = rest;
		Some(taken)
	}

	pub(crate) fn text(&mut self) -> Option<&'byte [u8]> {
		let end = self.rest.iter().position(|byte| *byte == 0)?;
		self.take(end)
	}

	pub(crate) fn time(&mut self) -> Option<IndexTime> {
		Some(IndexTime {
			second: self.number()?,
			nanosecond: self.number()?,
		})
	}
}
