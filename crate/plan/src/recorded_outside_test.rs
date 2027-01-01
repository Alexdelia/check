use trace::Access;

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};
use crate::test_support::first_use::with_first_use;

#[test]
fn outside_record_that_changed_is_judged_without_a_touched_file() {
	let mut bench = bench();
	bench.disk.write("../outside", "1");
	bench.ignore("local/rule", "1");
	let mut trace = trace_of(
		&bench,
		&[("a.txt", Access::Read), ("local/rule", Access::Read)],
	);
	let outside = bench
		.disk
		.path("..")
		.canonicalize()
		.unwrap()
		.join("outside");
	let _: Option<Access> = trace.access_map.insert(outside, Access::Read);
	assert_eq!(keep(&bench, &with_first_use(trace), LATER), RecordEnd::Kept);
	bench.as_base();
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);

	for name in ["../outside", "local/rule"] {
		bench.disk.write(name, "2");
		assert!(bench.outcome()[0].starts_with("a run "), "{name}");
		bench.disk.write(name, "1");
		assert_eq!(bench.outcome(), ["a skipped Untouched"], "{name}");
	}
}
