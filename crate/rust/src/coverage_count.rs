use serde::{Deserialize, Serialize};

const COMPLETE: f64 = 100.0;
const HUNDREDTH_PER_WHOLE: u64 = 10_000;
const HUNDREDTH_PER_PERCENT: u64 = 100;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CoverageCount {
	pub covered: u64,
	pub total: u64,
}

impl CoverageCount {
	#[must_use]
	pub fn meets(self, floor: f64) -> bool {
		if self.covered >= self.total {
			return true;
		}
		floor < COMPLETE && wide(self.covered) * COMPLETE >= floor * wide(self.total)
	}

	#[must_use]
	pub fn percent(self) -> String {
		if self.covered >= self.total {
			return "100%".to_owned();
		}
		let hundredth = self
			.covered
			.saturating_mul(HUNDREDTH_PER_WHOLE)
			.checked_div(self.total)
			.unwrap_or_default();
		format!(
			"{whole}.{rest:02}%",
			rest = hundredth % HUNDREDTH_PER_PERCENT,
			whole = hundredth
				.checked_div(HUNDREDTH_PER_PERCENT)
				.unwrap_or_default()
		)
	}
}

fn wide(count: u64) -> f64 {
	f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}
