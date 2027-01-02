use std::fs;
use std::path::PathBuf;

use trace::{Access, Trace};
use workspace::{Target, Workspace};

use crate::recorded_test::{LATER, keep, trace_of};
use crate::test_support::bench::Bench;
use crate::test_support::outcome::planned;
use crate::{
	RecordedOutcome, RecordedRun, unheld_list, unheld_recorded, unheld_used, unheld_wanted,
};

const INPUT: &str = "[check.a]\ncommand = [\"x\"]\ninput = [\"a.txt\", \"lib/*\"]\n";
const OWN: &str = "[check.a]\ncommand = [\"x\"]\n";

fn bench_of(setting: &str) -> Bench {
	let mut bench = Bench::new(setting, &[("a.txt", "a")]);
	bench.records = false;
	for name in ["lib/x.py", "lib/y.py", "Cargo.lock"] {
		bench.ignore(name, "1");
	}
	bench
}

fn staged(bench: &mut Bench) -> Workspace {
	bench.target = Target::Index(None);
	let workspace = bench.workspace();
	workspace
		.disk_at_start
		.set(Some(workspace.listing.clone()))
		.unwrap();
	workspace
}

fn with_copy<Output>(
	bench: &Bench,
	workspace: &Workspace,
	use_list: &[(&str, Access)],
	act: impl FnOnce(&RecordedRun<'_>) -> Output,
) -> Output {
	let copy = bench.disk.path("../copy");
	fs::create_dir_all(&copy).unwrap();
	let trace = Trace {
		access_map: use_list
			.iter()
			.map(|(name, access)| {
				let path = if name.is_empty() {
					copy.clone()
				} else {
					copy.join(name)
				};
				(path, *access)
			})
			.collect(),
		..Trace::default()
	};
	act(&RecordedRun {
		copied_list: &[],
		counts_whole_tree: false,
		now: bench.now,
		outcome: RecordedOutcome::Passed,
		run_folder_list: &[],
		started: LATER,
		store: &bench.store,
		trace: &trace,
		view: &workspace.view_of(&workspace.listing, &copy),
	})
}

fn path_list(name_list: &[&str]) -> Vec<PathBuf> {
	name_list.iter().map(PathBuf::from).collect()
}

#[test]
fn recorded_ignored_file_is_copied_and_told_except_a_lock_file() {
	let mut bench = bench_of(OWN);
	bench.pass();
	let used_list = ["lib/x.py", "Cargo.lock", "a.txt"].map(|name| (name, Access::Read));
	drop(keep(&bench, &trace_of(&bench, &used_list), LATER));
	let workspace = staged(&mut bench);
	let plan = bench.plan_of(&workspace).unwrap();
	let check = planned(&plan, "a");
	assert_eq!(
		unheld_list(check, &bench.store, &workspace).unwrap(),
		path_list(&["Cargo.lock", "lib/x.py"])
	);
	assert_eq!(
		unheld_recorded(check, &bench.store, &workspace).unwrap(),
		path_list(&["lib/x.py"])
	);
}

#[test]
fn run_in_a_copy_tells_what_it_used_unless_input_names_it() {
	for (setting, expected) in [(OWN, path_list(&["lib/x.py"])), (INPUT, Vec::new())] {
		let mut bench = bench_of(setting);
		let workspace = staged(&mut bench);
		let plan = bench.plan_of(&workspace).unwrap();
		let use_list = [
			("a.txt", Access::Read),
			("lib/x.py", Access::Read),
			("lib/y.py", Access::Absent),
		];
		let found = with_copy(&bench, &workspace, &use_list, |run| {
			unheld_used(planned(&plan, "a"), run, &workspace)
		});
		assert_eq!(found, expected);
	}
}

#[test]
fn run_in_a_copy_wants_what_it_asked_for_and_what_lies_beside_what_it_listed() {
	let mut bench = bench_of(OWN);
	let workspace = staged(&mut bench);
	bench.disk.write(".hidden", "1");
	bench.disk.write("big.bin", &"1".repeat(2_000_000));
	let plan = bench.plan_of(&workspace).unwrap();
	let wanted = |use_list: &[(&str, Access)]| -> Vec<PathBuf> {
		with_copy(&bench, &workspace, use_list, |run| {
			unheld_wanted(planned(&plan, "a"), run, &workspace)
				.into_iter()
				.collect()
		})
	};
	let asked = [("lib/x.py", Access::Absent), ("none", Access::Absent)];
	assert_eq!(wanted(&asked), path_list(&["lib/x.py"]));
	assert_eq!(wanted(&[("a.txt", Access::Read)]), path_list(&[]));
	assert_eq!(
		wanted(&[("", Access::List)]),
		path_list(&["Cargo.lock", "lib/x.py", "lib/y.py"])
	);
}
