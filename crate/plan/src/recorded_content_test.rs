use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use trace::{Access, StampTable, Trace};
use tree::Stamp;

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};
use crate::test_support::bench::Bench;
use crate::test_support::first_use::with_first_use;

fn age(bench: &Bench, name: &str, second: u64) {
	let time: SystemTime = UNIX_EPOCH.checked_add(Duration::from_secs(second)).unwrap();
	File::options()
		.write(true)
		.open(bench.disk.path(name))
		.unwrap()
		.set_modified(time)
		.unwrap();
}

fn is_remembered(bench: &Bench, name: &str) -> bool {
	let path = bench.disk.path(name);
	let file = bench.disk.path("../other/stamp");
	let table = StampTable::open(file.clone(), SystemTime::try_from(LATER).unwrap());
	drop(table.content(&path, &fs::metadata(&path).unwrap()).unwrap());
	table.keep().unwrap();
	file.exists()
}

fn looked_at(bench: &Bench, name: &str) -> Trace {
	let top = bench.disk.root.parent().unwrap();
	with_first_use(Trace {
		access_map: BTreeMap::from([(top.join(name), Access::Stat)]),
		..Trace::default()
	})
}

fn table_file(bench: &Bench) -> PathBuf {
	let workspace = bench.workspace();
	workspace.repository.worktree(&workspace.root).join("stamp")
}

#[test]
fn file_only_looked_at_outside_counts_by_its_content() {
	let mut bench = bench();
	bench.now = LATER;
	bench.disk.write("../outside", "1");
	age(&bench, "../outside", 7);
	let trace = looked_at(&bench, "outside");
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	age(&bench, "../outside", 9);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.write("../outside", "2");
	age(&bench, "../outside", 9);
	assert!(bench.outcome()[0].starts_with("a run "));
}

#[test]
fn known_content_of_a_worktree_is_kept_beside_it() {
	let mut bench = bench();
	bench.disk.write("../outside", "1");
	let trace = looked_at(&bench, "outside");
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert!(!table_file(&bench).exists());
	bench.now = LATER;
	assert_eq!(bench.outcome(), ["a passed 1"]);
	assert_eq!(
		table_file(&bench).exists(),
		is_remembered(&bench, "../outside")
	);
	fs::create_dir_all(table_file(&bench).parent().unwrap()).unwrap();
	fs::write(table_file(&bench), "broken").unwrap();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	assert_eq!(
		fs::read(table_file(&bench)).unwrap() != b"broken",
		is_remembered(&bench, "../outside")
	);
}

#[test]
fn kind_of_the_repository_is_no_input_of_a_listing() {
	let bench = bench();
	let repository = bench.disk.path(".git");
	fs::create_dir_all(&repository).unwrap();
	let root_listed = trace_of(&bench, &[("", Access::List)]);
	assert_eq!(keep(&bench, &root_listed, LATER), RecordEnd::Kept);
	fs::remove_dir_all(&repository).unwrap();
	fs::write(&repository, "gitdir: elsewhere").unwrap();
	assert_eq!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn passing_name_in_the_repository_is_no_input() {
	let bench = bench();
	let repository = bench.disk.path(".git");
	fs::create_dir_all(&repository).unwrap();
	let listed = trace_of(&bench, &[(".git", Access::List)]);
	assert_eq!(keep(&bench, &listed, LATER), RecordEnd::Kept);
	for name in ["COMMIT_EDITMSG", "index", "index.lock"] {
		fs::write(repository.join(name), "1").unwrap();
	}
	assert_eq!(bench.outcome(), ["a passed 1"]);
	fs::write(repository.join("MERGE_HEAD"), "1").unwrap();
	assert_ne!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn place_of_the_repository_is_an_input_and_its_state_is_not_looked_at() {
	let bench = bench();
	fs::create_dir_all(bench.disk.path(".git/info")).unwrap();
	let trace = trace_of(
		&bench,
		&[
			(".git", Access::Stat),
			(".git/info/exclude", Access::Absent),
		],
	);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	bench.disk.write("b.txt", "2");
	fs::write(bench.disk.path(".git/index"), "1").unwrap();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	fs::write(bench.disk.path(".git/info/exclude"), "a").unwrap();
	assert!(bench.outcome()[0].starts_with("a run "));
	fs::remove_dir_all(bench.disk.path(".git")).unwrap();
	assert!(bench.outcome()[0].starts_with("a run "));
}

#[test]
fn input_somebody_changed_before_the_run_wrote_its_known_content_back_proves_nothing() {
	let mut bench = bench();
	let before_the_run = bench.now.checked_sub(Duration::from_secs(1)).unwrap();
	bench.now = LATER;
	bench.disk.write("../outside", "1");
	let mut trace = looked_at(&bench, "outside");
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	let path = bench.disk.root.parent().unwrap().join("outside");
	let first = Stamp::of(&fs::metadata(&path).unwrap());
	trace.modified_set = BTreeSet::from([path.clone()]);
	trace.first_seen_map = BTreeMap::from([(path, first)]);

	bench.disk.write("../outside", "2");
	bench.disk.write("../outside", "1");
	assert_eq!(
		keep(&bench, &trace, before_the_run),
		RecordEnd::OwnChange(bench.disk.root.parent().unwrap().join("outside"))
	);
}
