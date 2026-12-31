use crate::Unreadable;

pub(crate) fn byte_array<const SIZE: usize>(
	content: &[u8],
	at: usize,
) -> Result<[u8; SIZE], Unreadable> {
	content
		.get(at..)
		.and_then(<[u8]>::first_chunk)
		.copied()
		.ok_or(Unreadable::Broken)
}

pub(crate) fn index(number: u32) -> usize {
	usize::try_from(number).unwrap_or(usize::MAX)
}

pub(crate) fn size(number: u64) -> Result<usize, Unreadable> {
	usize::try_from(number).map_err(|_error| Unreadable::Broken)
}

pub(crate) fn small(number: usize) -> Result<u32, Unreadable> {
	u32::try_from(number).map_err(|_error| Unreadable::Broken)
}

pub(crate) fn u16_at(content: &[u8], at: usize) -> Result<u16, Unreadable> {
	byte_array(content, at).map(u16::from_le_bytes)
}

pub(crate) fn u32_at(content: &[u8], at: usize) -> Result<u32, Unreadable> {
	byte_array(content, at).map(u32::from_le_bytes)
}

pub(crate) fn u64_at(content: &[u8], at: usize) -> Result<u64, Unreadable> {
	byte_array(content, at).map(u64::from_le_bytes)
}

pub(crate) fn wide(number: usize) -> u64 {
	u64::try_from(number).unwrap_or(u64::MAX)
}
