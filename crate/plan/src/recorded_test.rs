use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use trace::{Access, Refused, Trace, Unseen};
use workspace::Target;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::{outcome_list, planned, ready};
use crate::unrecorded_path::UnrecordedPath;
use crate::{RecordEnd, RecordedOutcome, RecordedRun};

pub(crate) const LATER: Timestamp = Timestamp::constant(4_000_000_000, 0);
const RECORDED: &str = "[check.a]\ncommand = [\"x\"]\ninput = \"recorded\"\n";

pub(crate) fn bench() -> Bench {
	Bench::new(RECORDED, &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")])
}

pub(crate) fn keep(bench: &Bench, trace: &Trace, started: Timestamp) -> RecordEnd {
	keep_with(bench, trace, started, RecordedOutcome::Passed, false)
}

fn keep_failure(bench: &Bench, trace: &Trace) -> RecordEnd {
	keep_with(bench, trace, LATER, RecordedOutcome::Failed, false)
}

pub(crate) fn keep_with(
	bench: &Bench,
	trace: &Trace,
	started: Timestamp,
	outcome: RecordedOutcome,
	counts_whole_tree: bool,
) -> RecordEnd {
	let listing = bench.listing();
	let run_folder = bench.disk.path("../run");
	planned(&bench.plan(), "a")
		.keep_recorded(&RecordedRun {
			counts_whole_tree,
			now: bench.now,
			outcome,
			run_folder_list: &[run_folder],
			started,
			store: &bench.store,
			trace,
			view: &bench.view(&listing),
		})
		.unwrap()
}

pub(crate) fn trace_of(bench: &Bench, access_list: &[(&str, Access)]) -> Trace {
	Trace {
		access_map: access_list
			.iter()
			.map(|(name, access)| (bench.disk.path(name), *access))
			.collect::<BTreeMap<_, _>>(),
		..Trace::default()
	}
}

fn kept(access_list: &[(&str, Access)]) -> Bench {
	let bench = bench();
	let trace = trace_of(&bench, access_list);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench
}

#[test]
fn only_what_was_read_runs_it_again() {
	let bench = kept(&[("a.txt", Access::Read), ("gone.txt", Access::Absent)]);
	bench.disk.write("b.txt", "2");
	bench.disk.write("new.txt", "");
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.write("a.txt", "2");
	assert!(bench.outcome()[0].starts_with("a run project"));
	bench.disk.write("a.txt", "a");
	assert_eq!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn missing_path_that_now_exists_runs_it_again() {
	let bench = kept(&[("a.txt", Access::Read), ("gone.txt", Access::Absent)]);
	bench.disk.write("gone.txt", "");
	assert!(bench.outcome()[0].starts_with("a run project"));
}

#[test]
fn listed_folder_and_outside_file_count() {
	let bench = bench();
	bench.disk.write("d/one", "");
	bench.disk.write("../outside", "1");
	let mut trace = trace_of(&bench, &[("d", Access::List)]);
	let outside = bench.disk.root.parent().unwrap().join("outside");
	let _: Option<Access> = trace.access_map.insert(outside, Access::Read);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.write("d/two", "");
	assert!(bench.outcome()[0].starts_with("a run "));
	bench.disk.remove("d/two");
	bench.disk.write("../outside", "2");
	assert!(bench.outcome()[0].starts_with("a run "));
}

#[test]
fn scope_follows_the_records() {
	let mut bench = kept(&[("a.txt", Access::Read), ("gone.txt", Access::Absent)]);
	bench.as_base();
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
	bench.disk.write("b.txt", "2");
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
	bench.disk.write("gone.txt", "");
	assert!(bench.outcome()[0].starts_with("a run "));
	bench.disk.remove("gone.txt");
	bench.disk.write("a.txt", "2");
	assert!(bench.outcome()[0].starts_with("a run "));
}

#[test]
fn record_that_does_not_parse_is_no_record() {
	let bench = kept(&[("a.txt", Access::Read)]);
	let identity = ready(&bench.plan(), "a").identity;
	let key = RecordedOutcome::Passed.key(&identity);
	bench
		.store
		.store()
		.push_record(&key, b"{\"input\":3}", 1, bench.now)
		.unwrap();
	assert!(bench.outcome()[0].starts_with("a run project"));
}

#[test]
fn force_and_changed_identity_forget_the_records() {
	let mut bench = kept(&[("a.txt", Access::Read)]);
	bench.option.force = true;
	assert!(bench.outcome()[0].starts_with("a run project"));
	bench.option.force = false;
	bench.setting(&RECORDED.replace("\"x\"", "\"y\""));
	assert!(bench.outcome()[0].starts_with("a run project"));
}

#[test]
fn expired_verdict_is_not_saved_by_its_records() {
	let mut bench = bench();
	bench.setting(&format!("{RECORDED}cache = \"24h\"\n"));
	bench.pass();
	let trace = trace_of(&bench, &[("a.txt", Access::Read)]);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.now = bench.now.checked_add(Duration::from_hours(25)).unwrap();
	assert_eq!(bench.outcome(), ["a run project: expired"]);
}

#[test]
fn records_of_the_worktree_say_nothing_of_the_index() {
	let mut bench = kept(&[("a.txt", Access::Read)]);
	bench.target = Target::Index(None);
	let staged = bench.workspace();
	bench.disk.write("a.txt", "2");
	assert!(outcome_list(&bench.plan_of(&staged).unwrap())[0].starts_with("a run "));
	bench.disk.write("a.txt", "a");
	assert!(outcome_list(&bench.plan_of(&staged).unwrap())[0].starts_with("a run "));
}

#[test]
fn stored_failure_counts_only_while_a_record_holds() {
	let bench = kept(&[("a.txt", Access::Read)]);
	bench.disk.write("../outside", "1");
	bench.disk.write("a.txt", "2");
	bench.fail("a");
	assert_eq!(bench.outcome(), ["a run project: recorded input changed"]);
	let outside = bench.disk.root.parent().unwrap().join("outside");
	let trace = Trace {
		access_map: BTreeMap::from([(outside, Access::Read)]),
		..Trace::default()
	};
	assert_eq!(keep_failure(&bench, &trace), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a failed project"]);
	bench.disk.write("../outside", "2");
	assert_eq!(bench.outcome(), ["a run project: recorded input changed"]);
	bench.disk.write("../outside", "1");
	assert_eq!(bench.outcome(), ["a failed project"]);
}

#[test]
fn record_of_a_failure_proves_no_pass() {
	let bench = bench();
	let trace = trace_of(&bench, &[("a.txt", Access::Read)]);
	assert_eq!(keep_failure(&bench, &trace), RecordEnd::Kept);
	bench.disk.write("b.txt", "2");
	assert!(bench.outcome()[0].starts_with("a run project"));
	bench.pass();
	assert!(bench.outcome()[0].starts_with("a run project"));
}

#[test]
fn run_that_cannot_be_trusted_is_left_out() {
	let bench = bench();
	let read = trace_of(&bench, &[("a.txt", Access::Read)]);
	let unseen = Trace {
		unseen_list: vec![Unseen::Repository(bench.disk.path(".git/HEAD"))],
		..read.clone()
	};
	let modified = |path: PathBuf| Trace {
		modified_set: BTreeSet::from([path]),
		..read.clone()
	};
	let started_before_the_edit = bench.now.checked_sub(Duration::from_secs(1)).unwrap();
	for (trace, started, word) in [
		(&unseen, LATER, "it read the git state in"),
		(
			&modified(bench.disk.path("a.txt")),
			LATER,
			"changed its own input",
		),
		(
			&modified(bench.disk.path(".git/index")),
			LATER,
			"changed its own input",
		),
		(&read, started_before_the_edit, "changed during the run"),
	] {
		let RecordEnd::LeftOut(cause) = keep(&bench, trace, started) else {
			panic!("{word}");
		};
		assert!(cause.contains(word), "{cause}");
		assert!(bench.outcome()[0].starts_with("a run project"));
	}
	for harmless in ["target/check/lint/x", "../run/x"] {
		let path = bench.disk.path(harmless);
		let clean: PathBuf = if harmless.starts_with("..") {
			bench.disk.path("../run").join("x")
		} else {
			path
		};
		assert_eq!(keep(&bench, &modified(clean), LATER), RecordEnd::Kept);
	}
}

#[test]
fn state_files_of_cargo_are_left_out() {
	let bench = bench();
	let workspace = bench.workspace();
	let home = Path::new("/h/.cargo");
	let unrecorded = UnrecordedPath::new(
		&workspace,
		&[("CARGO_HOME".into(), home.into())],
		Arc::default(),
	)
	.at(&bench.disk.root, &[]);
	for name in [".global-cache", ".package-cache", ".package-cache-mutate"] {
		assert!(unrecorded.covers(&home.join(name)));
	}
	for name in ["config.toml", "registry/.package-cache"] {
		assert!(!unrecorded.covers(&home.join(name)));
	}
	assert!(!unrecorded.covers(&bench.disk.path("target/x")));
}

#[test]
fn check_that_records_nothing_keeps_nothing() {
	let bench = Bench::new("[check.a]\ncommand = [\"x\"]\n", &[("a.txt", "a")]);
	let end = keep(&bench, &Trace::default(), LATER);
	assert!(matches!(end, RecordEnd::LeftOut(_)));
	assert_eq!(bench.outcome(), ["a run project: new"]);
}

#[test]
fn stored_pass_counts_only_while_a_record_holds() {
	for setting in [RECORDED.to_owned(), format!("{RECORDED}cache = \"24h\"\n")] {
		let bench = bench();
		bench.setting(&setting);
		bench.disk.write("../outside", "1");
		bench.pass();
		let outside = bench.disk.root.parent().unwrap().join("outside");
		let trace = Trace {
			access_map: BTreeMap::from([(outside, Access::Read)]),
			..Trace::default()
		};
		assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
		assert_eq!(bench.outcome(), ["a passed 1"]);
		bench.disk.write("../outside", "2");
		assert_eq!(bench.outcome(), ["a run project: recorded input changed"]);
		bench.disk.write("../outside", "1");
		assert_eq!(bench.outcome(), ["a passed 1"]);
	}
}

#[test]
fn run_that_found_nobody_at_an_address_is_left_out() {
	let bench = bench();
	let mut trace = trace_of(&bench, &[("a.txt", Access::Read)]);
	trace.refused_set = BTreeSet::from([Refused::Port("127.0.0.1:1".to_owned())]);
	assert_eq!(
		keep(&bench, &trace, LATER),
		RecordEnd::LeftOut("nobody answered it at 127.0.0.1:1".to_owned())
	);
}
