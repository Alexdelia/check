use std::collections::BTreeSet;
use std::path::PathBuf;

use environment::CheckEnvironment;
use jiff::Timestamp;
use tree::WorktreeListing;
use verdict::Subject;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::{planned, ready};
use crate::{Plan, PlanState, PlannedCheck, ReadyCheck, RenewalRequest};

const FILE: &str = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = [\"*.dic\"]\n";
const FOLDER: &str =
	"[check.a]\ncommand = [\"x\"]\nmarker = \"p.json\"\ninput = [\"*.js\", \"p.json\"]\n";
const PROJECT: &str = "[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\", \"note\"]\n";

fn file_set(name_list: &[&str]) -> BTreeSet<Subject> {
	name_list
		.iter()
		.map(|name| Subject::File(PathBuf::from(name)))
		.collect()
}

fn renewed(
	bench: &Bench,
	plan: &Plan,
	before: &WorktreeListing,
	subject_set: &BTreeSet<Subject>,
) -> PlannedCheck {
	let listing = bench.listing();
	planned(plan, "a")
		.renewed(&RenewalRequest {
			before: &before.tree,
			now: Timestamp::UNIX_EPOCH,
			store: None,
			subject_set,
			trusted_set: None,
			view: &bench.view(&listing),
		})
		.unwrap()
}

fn state(check: &PlannedCheck) -> &ReadyCheck {
	match &check.state {
		PlanState::Ready(ready) => ready,
		PlanState::Blocked(_) | PlanState::Skipped(_) => panic!("not ready"),
	}
}

#[test]
fn renewed_check_is_the_plan_of_the_files_as_they_are_now() {
	let mut bench = Bench::new(PROJECT, &[("a.txt", "a")]);
	bench.ignore("note", "n");
	let plan = bench.plan();
	let before = bench.listing();
	bench.disk.write("a.txt", "2");
	bench.disk.write("b.txt", "2");
	bench.disk.write("note", "2");
	let check = renewed(&bench, &plan, &before, &BTreeSet::from([Subject::Project]));
	let now = bench.plan();
	let (found, expected) = (state(&check), ready(&now, "a"));

	assert_eq!(found.run_list, expected.run_list);
	assert_eq!(found.identity, expected.identity);
	assert_eq!(found.input_set, expected.input_set);
	assert_eq!(found.record, expected.record);
	assert_eq!(found.work, expected.work);
	assert_ne!(found.run_list, ready(&plan, "a").run_list);
}

#[test]
fn renewal_keeps_the_named_files_that_are_still_there_and_takes_the_new_ones() {
	let bench = Bench::new(
		FILE,
		&[
			("a.txt", "a"),
			("b.txt", "b"),
			("c.txt", "c"),
			("d.dic", ""),
		],
	);
	let plan = bench.plan();
	let before = bench.listing();
	bench.disk.write("b.txt", "2");
	bench.disk.write("d.txt", "2");
	bench.disk.remove("c.txt");
	let check = renewed(&bench, &plan, &before, &file_set(&["b.txt", "c.txt"]));
	let found = state(&check);
	let now = bench.plan();

	assert_eq!(
		found
			.run_list
			.iter()
			.map(|unit| unit.subject.clone())
			.collect::<BTreeSet<_>>(),
		file_set(&["b.txt", "d.txt"])
	);
	assert_eq!(found.run_list, ready(&now, "a").run_list[1..]);
	assert_eq!(
		found.input_set,
		["b.txt", "d.dic", "d.txt"].map(PathBuf::from).into()
	);
	assert_eq!(found.shared_set, [PathBuf::from("d.dic")].into());
}

#[test]
fn renewal_leaves_out_a_folder_without_its_marker() {
	let bench = Bench::new(
		FOLDER,
		&[
			("a/p.json", ""),
			("a/a.js", ""),
			("b/p.json", ""),
			("b/b.js", ""),
		],
	);
	let plan = bench.plan();
	let before = bench.listing();
	bench.disk.remove("a/p.json");
	let subject_set: BTreeSet<Subject> = ready(&plan, "a")
		.run_list
		.iter()
		.map(|unit| unit.subject.clone())
		.collect();
	let check = renewed(&bench, &plan, &before, &subject_set);

	assert_eq!(subject_set.len(), 2);
	assert_eq!(
		state(&check).run_list.first().map(|unit| &unit.subject),
		Some(&Subject::Directory(PathBuf::from("b")))
	);
	assert_eq!(state(&check).run_list.len(), 1);
}

#[test]
fn renewal_forgets_what_the_store_answered() {
	let bench = Bench::new(FILE, &[("a.txt", "a"), ("b.txt", "b")]);
	bench.fail("a");
	bench.disk.write("b.txt", "2");
	let plan = bench.plan();
	let before = bench.listing();
	assert_eq!(ready(&plan, "a").failed_list.len(), 1);
	let check = renewed(&bench, &plan, &before, &file_set(&["b.txt"]));

	assert_eq!(state(&check).failed_list, []);
	assert_eq!(state(&check).input_set, [PathBuf::from("b.txt")].into());
}

#[test]
fn each_unit_is_asked_again_when_the_identity_moved() {
	let bench = Bench::new(FILE, &[("a.txt", "a"), ("b.txt", "b"), ("d.dic", "")]);
	bench.pass();
	bench.disk.write("b.txt", "2");
	let plan = bench.plan();
	assert_eq!(ready(&plan, "a").passed_list.len(), 1);
	let before = bench.listing();
	let subject_set = planned(&plan, "a")
		.subject_set(&bench.view(&before))
		.unwrap();
	bench.disk.write("d.dic", "2");
	let check = renewed(&bench, &plan, &before, &subject_set);

	assert_eq!(subject_set, file_set(&["a.txt", "b.txt"]));
	assert_ne!(state(&check).identity, ready(&plan, "a").identity);
	assert_eq!(state(&check).run_list.len(), 2);
}

#[test]
fn renewal_of_a_run_for_named_paths_takes_no_new_file() {
	let mut bench = Bench::new(FILE, &[("a.txt", "a"), ("d.dic", "")]);
	bench.option.path_list = vec![PathBuf::from("a.txt")];
	let plan = bench.plan();
	let before = bench.listing();
	bench.disk.write("b.txt", "2");
	let check = renewed(&bench, &plan, &before, &file_set(&["a.txt"]));

	assert_eq!(state(&check).run_list, ready(&plan, "a").run_list);
}

#[test]
fn renewal_of_a_forced_run_trusts_only_what_it_judged_itself() {
	let bench = Bench::new(FILE, &[("a.txt", "a"), ("b.txt", "b"), ("d.dic", "")]);
	let plan = bench.plan();
	bench.pass();
	let before = bench.listing();
	let run_list = &ready(&plan, "a").run_list;
	let check = planned(&plan, "a")
		.renewed(&RenewalRequest {
			before: &before.tree,
			now: Timestamp::UNIX_EPOCH,
			store: Some(&bench.store),
			subject_set: &file_set(&["a.txt", "b.txt"]),
			trusted_set: Some(&BTreeSet::from([run_list[0].key])),
			view: &bench.view(&before),
		})
		.unwrap();

	assert_eq!(state(&check).passed_list, [run_list[0].key]);
	assert_eq!(state(&check).run_list, run_list[1..]);
}

#[test]
fn renewed_check_keeps_what_was_found_out_about_its_environment() {
	let mut bench = Bench::new(PROJECT, &[("a.txt", "a")]);
	bench.environment = CheckEnvironment {
		guessed: Some("venv".to_owned()),
		uncompared: Some("poetry keeps its environment elsewhere".to_owned()),
		warning_list: vec!["2 environments".to_owned()],
		..CheckEnvironment::default()
	};
	let plan = bench.plan();
	let before = bench.listing();
	bench.disk.write("a.txt", "2");
	let check = renewed(&bench, &plan, &before, &BTreeSet::from([Subject::Project]));

	assert!(plan.warning_list.contains(&"2 environments".to_owned()));
	assert_eq!(state(&check).environment, bench.environment);
}
