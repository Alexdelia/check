use std::ops::RangeInclusive;

use crate::Unreadable;
use crate::number::{index, u32_at, u64_at};

pub(crate) const ENTRY_SIZE: usize = 24;
pub(crate) const POINTER_KIND: u32 = 1;
const ADDEND_AT: usize = 16;
const KIND_AT: usize = 8;
const KNOWN_KIND_LIST: [RangeInclusive<u32>; 5] = [0..=4, 9..=15, 17..=31, 34..=36, 41..=51];
const SYMBOL_AT: usize = 12;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Relocation {
	pub addend: i64,
	pub kind: u32,
	pub offset: u64,
	pub symbol: usize,
}

impl Relocation {
	pub(crate) fn read(entry: &[u8]) -> Result<Self, Unreadable> {
		let kind = u32_at(entry, KIND_AT)?;
		if !KNOWN_KIND_LIST.iter().any(|known| known.contains(&kind)) {
			return Err(Unreadable::UnknownRelocation(kind));
		}
		Ok(Self {
			addend: u64_at(entry, ADDEND_AT)?.cast_signed(),
			kind,
			offset: u64_at(entry, 0)?,
			symbol: index(u32_at(entry, SYMBOL_AT)?),
		})
	}
}
