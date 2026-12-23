use crate::{CoverageCount, CoverageFloor, CoverageReport};

const FULL: CoverageCount = CoverageCount {
	covered: 2,
	total: 2,
};
const HALF: CoverageCount = CoverageCount {
	covered: 1,
	total: 2,
};

fn report(function: CoverageCount, line: CoverageCount, region: CoverageCount) -> CoverageReport {
	CoverageReport {
		floor: CoverageFloor {
			function: 90.5,
			line: 100.0,
			region: 100.0,
		},
		function,
		line,
		region,
	}
}

#[test]
fn every_floor_must_be_met() {
	assert!(report(FULL, FULL, FULL).passed());
	assert!(!report(HALF, FULL, FULL).passed());
	assert!(!report(FULL, HALF, FULL).passed());
	assert!(!report(FULL, FULL, HALF).passed());
}

#[test]
fn each_total_is_written_with_its_floor() {
	assert_eq!(
		report(HALF, FULL, HALF)
			.metric_list()
			.map(|metric| metric.text),
		[
			"lines 100% (2/2), floor 100%",
			"functions 50.00% (1/2), floor 90.5%",
			"regions 50.00% (1/2), floor 100%"
		]
	);
}
