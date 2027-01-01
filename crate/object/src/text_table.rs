use crate::Unreadable;
use crate::number::index;

const SHARED_NAME_FACTOR: usize = 16;

pub(crate) struct TextTable {
	free: usize,
}

impl TextTable {
	pub(crate) fn name<'content>(
		&mut self,
		table: &'content [u8],
		at: u32,
	) -> Result<&'content [u8], Unreadable> {
		if at == 0 {
			return Ok(&[]);
		}
		let name = table
			.get(index(at)..)
			.and_then(|rest| {
				rest.get(..self.free.min(rest.len()))?
					.split(|byte| *byte == 0)
					.next()
			})
			.ok_or(Unreadable::Broken)?;
		self.free = self
			.free
			.checked_sub(name.len().saturating_add(1))
			.ok_or(Unreadable::Broken)?;
		Ok(name)
	}

	pub(crate) const fn new(file_size: usize) -> Self {
		Self {
			free: file_size.saturating_mul(SHARED_NAME_FACTOR),
		}
	}
}
