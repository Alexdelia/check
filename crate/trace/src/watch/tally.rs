use std::collections::BTreeSet;

use crate::watch::halt::Halt;

const LONGEST_GAP: u64 = 1_000_000;

#[derive(Debug, Default)]
pub(crate) struct Tally {
	end: Option<u64>,
	first: Option<u64>,
	halt: Halt,
	halted: Option<u64>,
	is_broken: bool,
	missing_set: BTreeSet<u64>,
	next: u64,
}

impl Tally {
	pub(crate) fn count(&mut self, id: u64) {
		if self.halt.is_told() {
			let _: &mut u64 = self.halted.get_or_insert(self.next);
		}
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

	pub(crate) fn is_whole(&self) -> bool {
		self.is_whole_before(self.end)
	}

	fn is_whole_before(&self, last: Option<u64>) -> bool {
		!self.is_broken && last.is_some_and(|end| self.missing_set.range(..end).next().is_none())
	}

	pub(crate) fn is_whole_until_the_halt(&self) -> bool {
		if self.halt.is_told() {
			self.is_whole_before(self.halted.or(Some(self.next)))
		} else {
			self.is_whole()
		}
	}

	pub(crate) fn lose(&mut self, id: u64) {
		let at = self.place_of(id);
		let _: bool = self.missing_set.insert(at);
	}

	pub(crate) fn new(halt: Halt) -> Self {
		Self {
			halt,
			..Self::default()
		}
	}

	fn place_of(&mut self, id: u64) -> u64 {
		id.wrapping_sub(*self.first.get_or_insert(id))
	}
}
