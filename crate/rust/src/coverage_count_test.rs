use crate::CoverageCount;

const fn count(covered: u64, total: u64) -> CoverageCount {
	CoverageCount { covered, total }
}

#[test]
fn full_floor_compares_counts() {
	assert!(!count(99_999_999, 100_000_000).meets(100.0));
	assert!(count(3, 3).meets(100.0));
	assert!(count(0, 0).meets(100.0));
}

#[test]
fn lower_floor_is_met_from_its_exact_share() {
	assert!(count(9, 10).meets(90.0));
	assert!(!count(8, 10).meets(90.0));
	assert!(!count(8999, 10_000).meets(90.0));
	assert!(count(0, 10).meets(0.0));
}

#[test]
fn percentage_is_never_rounded_up() {
	assert_eq!(count(47_180, 47_187).percent(), "99.98%");
	assert_eq!(count(99_999_999, 100_000_000).percent(), "99.99%");
	assert_eq!(count(1, 20).percent(), "5.00%");
	assert_eq!(count(5, 5).percent(), "100%");
}
