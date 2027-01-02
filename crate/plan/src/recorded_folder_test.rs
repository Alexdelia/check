use std::fs;
use std::path::PathBuf;

use trace::{Access, Trace};

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};
use crate::test_support::bench::Bench;
use crate::test_support::first_use::with_first_use;

fn is_kept(
	name: &str,
	access: Access,
	before: impl FnOnce(&Bench),
	during: impl FnOnce(&Bench),
) -> bool {
	is_kept_with(name, access, &[], before, during)
}

fn is_kept_with(
	name: &str,
	access: Access,
	written_list: &[&str],
	before: impl FnOnce(&Bench),
	during: impl FnOnce(&Bench),
) -> bool {
	let bench = bench();
	fs::create_dir_all(bench.disk.path("ignored")).unwrap();
	before(&bench);
	let trace = Trace {
		written_set: written_list
			.iter()
			.map(|written| bench.disk.path(written))
			.collect(),
		..trace_of(&bench, &[(name, access)])
	};
	during(&bench);
	keep(&bench, &trace, LATER) == RecordEnd::Kept
}

fn make(bench: &Bench, name: &str) {
	fs::create_dir_all(bench.disk.path(name)).unwrap();
}

fn outside(bench: &Bench, name: &str) -> PathBuf {
	bench.disk.root.parent().unwrap().join(name)
}

#[test]
fn folder_that_took_the_place_of_a_file_during_the_run_is_never_stored() {
	for access in [Access::Read, Access::Stat] {
		assert!(!is_kept(
			"ignored/x",
			access,
			|bench| bench.disk.write("ignored/x", "1"),
			|bench| {
				bench.disk.remove("ignored/x");
				make(bench, "ignored/x");
			},
		));
	}
	let bench = bench();
	fs::write(outside(&bench, "x"), "1").unwrap();
	let trace = with_first_use(Trace {
		access_map: [(outside(&bench, "x"), Access::Stat)].into(),
		..Trace::default()
	});
	fs::remove_file(outside(&bench, "x")).unwrap();
	fs::create_dir_all(outside(&bench, "x")).unwrap();
	assert_ne!(keep(&bench, &trace, LATER), RecordEnd::Kept);
}

#[test]
fn folder_that_appeared_during_the_run_is_never_stored() {
	assert!(!is_kept(
		"ignored/x",
		Access::Stat,
		|_| {},
		|bench| make(bench, "ignored/x"),
	));
	assert!(!is_kept_with(
		"ignored/x",
		Access::Stat,
		&["ignored/x/own"],
		|_| {},
		|bench| bench.disk.write("ignored/x/own", "1"),
	));
}

#[test]
fn name_somebody_else_adds_to_a_folder_the_run_writes_into_is_never_stored() {
	assert!(!is_kept_with(
		"ignored/x",
		Access::List,
		&["ignored/x/own"],
		|bench| make(bench, "ignored/x"),
		|bench| {
			for name in ["ignored/x/foreign", "ignored/x/own"] {
				bench.disk.write(name, "1");
			}
		},
	));
}

#[test]
fn old_folder_moved_in_during_the_run_is_never_stored() {
	assert!(!is_kept(
		"ignored/x",
		Access::Stat,
		|bench| make(bench, "ignored/old"),
		|bench| bench.disk.rename("ignored/old", "ignored/x"),
	));
}

#[test]
fn name_added_during_the_run_counts_only_in_a_listed_folder() {
	for (access, written_list, expected) in [
		(Access::Stat, &[][..], true),
		(Access::Stat, &["ignored/x/new"], true),
		(Access::List, &[], false),
		(Access::List, &["ignored/x/new"], true),
	] {
		assert_eq!(
			is_kept_with(
				"ignored/x",
				access,
				written_list,
				|bench| make(bench, "ignored/x"),
				|bench| bench.disk.write("ignored/x/new", "1"),
			),
			expected,
			"{access:?} {written_list:?}"
		);
	}
}
