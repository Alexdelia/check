use std::path::PathBuf;

use trace::Access;
use workspace::Target;

use crate::recorded_test::{LATER, bench, trace_of};
use crate::test_support::bench::Bench;
use crate::test_support::outcome::planned;
use crate::{
	OutwardDifference, RecordedOutcome, RecordedRun, foreign_input, neighbor_list,
	outward_difference,
};

const NAMING: &str = "[check.a]\ncommand = [\"x\", \"../beside\"]\n";

fn foreign(bench: &Bench, name: &str) -> Option<PathBuf> {
	let copy = bench.disk.path("../copy");
	for (file, text) in [("a.txt", "a"), ("b.txt", "b")] {
		bench.disk.write(&format!("../copy/{file}"), text);
	}
	let workspace = bench.workspace();
	bench.disk.write("a.txt", "edit");
	let listing = workspace.listing.clone();
	let found = foreign_input(
		planned(&bench.plan_of(&workspace).unwrap(), "a"),
		&RecordedRun {
			copied_list: &[],
			counts_whole_tree: false,
			now: bench.now,
			outcome: RecordedOutcome::Passed,
			run_folder_list: &[],
			started: LATER,
			store: &bench.store,
			trace: &trace_of(bench, &[(name, Access::Read)]),
			view: &workspace.view_of(&listing, &copy),
		},
	)
	.unwrap();
	bench.disk.write("a.txt", "a");
	found
}

#[test]
fn file_of_the_worktree_is_foreign_when_its_content_is_not_the_judged_one() {
	let mut bench = bench();
	bench.target = Target::Index(None);
	assert_eq!(foreign(&bench, "a.txt"), Some(PathBuf::from("a.txt")));
	assert_eq!(foreign(&bench, "b.txt"), None);
}

#[test]
fn file_beside_the_repository_is_asked_for_and_told_when_the_copy_lacks_it() {
	let bench = Bench::new(NAMING, &[("a.txt", "a")]);
	bench.disk.write("../beside", "1");
	bench.disk.write("../other/copy/a.txt", "a");
	let plan = bench.plan();
	let check = planned(&plan, "a");
	let cache = bench.disk.path("../cache");
	assert!(neighbor_list(check, &bench.disk.root, &cache).contains(&PathBuf::from("../beside")));
	let copy = bench.disk.path("../other/copy");
	assert_eq!(
		outward_difference(check, &bench.disk.root, &copy).unwrap(),
		Some(OutwardDifference::Lost("../beside".into()))
	);
	bench.disk.write("../other/beside", "1");
	assert_eq!(
		outward_difference(check, &bench.disk.root, &copy).unwrap(),
		None
	);
}
