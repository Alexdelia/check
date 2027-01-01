use crate::Undecided;

pub(crate) fn index(number: u32) -> usize {
	usize::try_from(number).unwrap_or(usize::MAX)
}

pub(crate) fn small(number: usize) -> Result<u32, Undecided> {
	u32::try_from(number).map_err(|_error| Undecided::TooLarge)
}
