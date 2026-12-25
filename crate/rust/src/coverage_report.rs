use serde::{Deserialize, Serialize};

use crate::{CoverageCount, CoverageFloor};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CoverageReport {
	pub floor: CoverageFloor,
	pub function: CoverageCount,
	pub line: CoverageCount,
	pub region: CoverageCount,
}

impl CoverageReport {
	pub(crate) fn metric_list(&self) -> [CoverageMetric; 3] {
		[
			CoverageMetric::new("lines", self.line, self.floor.line),
			CoverageMetric::new("functions", self.function, self.floor.function),
			CoverageMetric::new("regions", self.region, self.floor.region),
		]
	}

	#[must_use]
	pub fn passed(&self) -> bool {
		self.metric_list().iter().all(|metric| metric.met)
	}
}

#[derive(Clone, Debug)]
pub(crate) struct CoverageMetric {
	pub met: bool,
	pub text: String,
}

impl CoverageMetric {
	fn new(name: &str, count: CoverageCount, floor: f64) -> Self {
		Self {
			met: count.meets(floor),
			text: format!(
				"{name} {percent} ({covered}/{total}), floor {floor}%",
				covered = count.covered,
				percent = count.percent(),
				total = count.total
			),
		}
	}
}
