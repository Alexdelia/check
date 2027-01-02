use std::collections::BTreeSet;

const LONGEST_GAP: u64 = 1_000_000;

#[derive(Debug, Default)]
pub(crate) struct Tally {
	end: Option<u64>,
	first: Option<u64>,
	is_broken: bool,
	missing_set: BTreeSet<u64>,
	next: u64,
}

impl Tally {
	pub(crate) fn count(&mut self, id: u64) {
		let at = self.place_of(id);
		if at < self.next {
			let _: bool = self.missing_set.remove(&at);
		} else if at.saturating_sub(self.next) > LONGEST_GAP {
			self.is_broken = true;
		} else {
			self.missing_set.extend(self.next..at);
			self.next = at.saturating_add(1);
		}
	}

	pub(crate) fn end_at(&mut self, id: u64) {
		let at = self.place_of(id);
		let _: &mut u64 = self.end.get_or_insert(at);
	}

	pub(crate) const fn has_an_end(&self) -> bool {
		!self.is_broken && self.end.is_some()
	}

	pub(crate) fn lose(&mut self, id: u64) {
		let at = self.place_of(id);
		let _: bool = self.missing_set.insert(at);
	}

	pub(crate) fn misses_a_call(&self) -> bool {
		self.end
			.is_some_and(|end| self.missing_set.range(..end).next().is_some())
	}

	fn place_of(&mut self, id: u64) -> u64 {
		id.wrapping_sub(*self.first.get_or_insert(id))
	}
}
