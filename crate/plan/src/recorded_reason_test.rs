use trace::Access;

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};
use crate::test_support::bench::Bench;

type Change = fn(&Bench);

fn reason_after(access_list: &[(&str, Access)], change: Change) -> String {
	let bench = bench();
	bench.disk.write(".git/HEAD", "1");
	bench.disk.write(".git/index", "1");
	bench.disk.write(".git/sharedindex.1", "1");
	bench.disk.write("d/one", "1");
	bench.pass();
	let trace = trace_of(&bench, access_list);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	change(&bench);
	bench.outcome().concat()
}

#[test]
fn changed_listing_names_what_is_new_or_gone() {
	let case_list: [(&str, Change, &str); 3] = [
		("", |bench| bench.disk.write("n", ""), "n is new"),
		("", |bench| bench.disk.remove("b.txt"), "b.txt is gone"),
		("d", |bench| bench.disk.write("d/n", ""), "d/n is new"),
	];
	for (folder, change, reason) in case_list {
		assert_eq!(
			reason_after(&[(folder, Access::List)], change),
			format!("a run project: {reason}")
		);
	}
}

#[test]
fn state_of_git_is_1_cause_and_names_the_file_behind_it() {
	let git_list = [
		(".git/index", Access::Read),
		(".git/sharedindex.1", Access::Read),
	];
	assert_eq!(
		reason_after(&git_list, |bench| bench.disk.write("d/one", "2")),
		"a run project: state of git changed: d/one"
	);
	assert_eq!(
		reason_after(&[(".git/HEAD", Access::Read)], |bench| {
			bench.disk.write(".git/HEAD", "2");
		}),
		"a run project: .git/HEAD changed"
	);
	let with_a_file = [git_list.as_slice(), &[("a.txt", Access::Read)]].concat();
	assert_eq!(
		reason_after(&with_a_file, |bench| bench.disk.write("a.txt", "2")),
		"a run project: a.txt changed +1"
	);
}
