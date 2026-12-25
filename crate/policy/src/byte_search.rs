use std::io::BufRead as _;
use std::iter;

pub(crate) fn byte_position(text: &[u8], needle: u8) -> Option<usize> {
	let mut remaining = text;
	let passed = remaining.skip_until(needle).ok()?;
	let last = passed.checked_sub(1)?;
	(text.get(last) == Some(&needle)).then_some(last)
}

pub(crate) fn byte_position_list(text: &[u8], needle: u8) -> impl Iterator<Item = usize> {
	let mut searched = 0_usize;
	iter::from_fn(move || {
		let found = searched.saturating_add(byte_position(text.get(searched..)?, needle)?);
		searched = found.saturating_add(1);
		Some(found)
	})
}
