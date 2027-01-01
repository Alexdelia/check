use crate::trouble::Attempt;

const WIDER: usize = 3;

pub(crate) struct StepSearch<F> {
	pub is_cut: bool,
	pub is_shown: F,
	pub left: usize,
}

impl<F> StepSearch<F> {
	fn fewer<T>(&mut self, all: Vec<T>, width: usize) -> Attempt<Vec<T>>
	where
		F: FnMut(&[T]) -> Attempt<bool>,
		T: Clone,
	{
		let mut found = all;
		let mut at = 0_usize;
		while at.saturating_add(1) < found.len() {
			let last = found.len().saturating_sub(1);
			let end = at.saturating_add(width).min(last);
			let part: Vec<T> = found
				.iter()
				.take(at)
				.chain(found.iter().skip(end))
				.cloned()
				.collect();
			if self.shows(&part)? {
				found = part;
			} else {
				at = end;
			}
		}
		Ok(found)
	}

	pub(crate) fn shortest<T>(&mut self, all: &[T]) -> Attempt<Option<Vec<T>>>
	where
		F: FnMut(&[T]) -> Attempt<bool>,
		T: Clone,
	{
		let Some(mut found) = self.tail(all)? else {
			return Ok(None);
		};
		let mut width = found.len().div_ceil(2);
		loop {
			let known = found.len();
			found = self.fewer(found, width)?;
			if self.is_cut || (width == 1 && found.len() == known) {
				return Ok(Some(found));
			}
			width = width.div_ceil(2);
		}
	}

	fn shows<T>(&mut self, part: &[T]) -> Attempt<bool>
	where
		F: FnMut(&[T]) -> Attempt<bool>,
	{
		let Some(rest) = self.left.checked_sub(1) else {
			self.is_cut = true;
			return Ok(false);
		};
		self.left = rest;
		(self.is_shown)(part)
	}

	fn tail<T>(&mut self, all: &[T]) -> Attempt<Option<Vec<T>>>
	where
		F: FnMut(&[T]) -> Attempt<bool>,
		T: Clone,
	{
		let mut width = 1_usize;
		loop {
			let from = all.len().saturating_sub(width);
			let part = all.get(from..).unwrap_or_default();
			if self.shows(part)? {
				return Ok(Some(part.to_vec()));
			}
			if width >= all.len() || self.is_cut {
				return Ok(None);
			}
			width = width.saturating_mul(WIDER);
		}
	}
}
