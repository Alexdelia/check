use std::collections::BTreeSet;
use std::time::Duration;

use trace::{Access, Trace};

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};

#[test]
fn file_that_appeared_after_it_was_absent_is_left_out_unless_the_run_made_it() {
	let bench = bench();
	let before = bench.now.checked_sub(Duration::from_secs(1)).unwrap();
	let absent = trace_of(&bench, &[("a.txt", Access::Absent)]);
	let own = Trace {
		created_set: BTreeSet::from([bench.disk.path("a.txt")]),
		written_set: BTreeSet::from([bench.disk.path("a.txt")]),
		..absent.clone()
	};
	assert_eq!(
		keep(&bench, &absent, before),
		RecordEnd::LeftOut("a.txt changed during the run".to_owned())
	);
	assert_eq!(keep(&bench, &own, before), RecordEnd::Kept);
	assert_eq!(keep(&bench, &absent, LATER), RecordEnd::Kept);
}
