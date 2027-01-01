const FIRST_FACTOR: u64 = 0xbf58_476d_1ce4_e5b9;
const GOLDEN_STEP: u64 = 0x9e37_79b9_7f4a_7c15;
const PERCENT: u64 = 100;
const SECOND_FACTOR: u64 = 0x94d0_49bb_1331_11eb;

#[derive(Clone, Debug)]
pub(crate) struct Random {
	state: u64,
}

impl Random {
	pub(crate) fn below(&mut self, bound: usize) -> usize {
		let wide = u64::try_from(bound).unwrap_or(u64::MAX).max(1);
		usize::try_from(self.next().checked_rem(wide).unwrap_or_default()).unwrap_or_default()
	}

	pub(crate) fn chance(&mut self, percent: u64) -> bool {
		self.next().checked_rem(PERCENT).unwrap_or_default() < percent
	}

	pub(crate) fn choice<'item, T>(&mut self, item_list: &'item [T]) -> Option<&'item T> {
		item_list.get(self.below(item_list.len()))
	}

	pub(crate) const fn next(&mut self) -> u64 {
		self.state = self.state.wrapping_add(GOLDEN_STEP);
		let first = (self.state ^ (self.state >> 30_u32)).wrapping_mul(FIRST_FACTOR);
		let second = (first ^ (first >> 27_u32)).wrapping_mul(SECOND_FACTOR);
		second ^ (second >> 31_u32)
	}

	pub(crate) const fn of_step(seed: u64, step: u64) -> Self {
		let mut start = Self { state: seed };
		let salt = start.next();
		Self {
			state: salt ^ step.wrapping_mul(SECOND_FACTOR),
		}
	}

	pub(crate) fn weighted<'item, T>(
		&mut self,
		item_list: &'item [(usize, T)],
	) -> Option<&'item T> {
		let total = item_list.iter().map(|(weight, _)| *weight).sum();
		let mut left = self.below(total);
		item_list
			.iter()
			.find(|(weight, _)| {
				left.checked_sub(*weight).is_none_or(|rest| {
					left = rest;
					false
				})
			})
			.map(|(_, item)| item)
	}
}
