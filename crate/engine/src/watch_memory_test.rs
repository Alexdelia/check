use std::collections::BTreeSet;

use clock::{Clock as _, SystemClock};
use once::{KeyEncoder, Store};
use tempfile::TempDir;
use verdict::VerdictStore;

use crate::ruling::Outcome;
use crate::trace_report::{Change, ChangeKind, FirstRun};
use crate::watch_memory::WatchMemory;

const CAUSE: &str = "it traces another program";

fn change(kind: ChangeKind, outcome: Outcome) -> Change {
	Change {
		cause: CAUSE.to_owned(),
		first: FirstRun {
			outcome,
			root: "/a".into(),
			started: SystemClock::start().now(),
			text: "wrong".to_owned(),
			trace: None,
		},
		kind,
	}
}

fn ring(outcome: Outcome) -> Change {
	change(
		ChangeKind::Ring(BTreeSet::from(["node".to_owned()])),
		outcome,
	)
}

#[test]
fn memory_is_kept_for_1_check() {
	let folder = TempDir::new().unwrap();
	let store = VerdictStore::new(Store::open(folder.path()));
	let now = SystemClock::start().now();
	let [one, other] = ["one", "other"].map(|name| KeyEncoder::new(name, 1).key());
	let memory = WatchMemory::default().learned(
		&change(ChangeKind::Lasting, Outcome::Failed),
		Outcome::Passed,
		"",
	);

	memory.keep(&store, &one).unwrap();
	assert_eq!(WatchMemory::of(&store, &one, now).unwrap(), memory);
	assert_eq!(
		WatchMemory::of(&store, &other, now).unwrap(),
		WatchMemory::default()
	);
}

#[test]
fn check_is_traced_again_after_more_and_more_runs() {
	let lasting = change(ChangeKind::Lasting, Outcome::Failed);
	let mut memory = WatchMemory::default();
	for expected in [1_u32, 2, 4, 8, 16, 16] {
		memory = memory.learned(&lasting, Outcome::Passed, "wrong");
		let mut skipped_count = 0_u32;
		while memory.obstacle().is_some() {
			assert_eq!(memory.obstacle(), Some(CAUSE));
			memory = memory.skipped();
			skipped_count = skipped_count.saturating_add(1);
		}
		assert_eq!(skipped_count, expected);
	}
	assert_eq!(memory.traced(), WatchMemory::default());
}

#[test]
fn other_result_without_a_ring_is_only_a_doubt_until_it_comes_again() {
	let once = WatchMemory::default().learned(&ring(Outcome::Failed), Outcome::Passed, "wrong");
	assert_eq!(once.obstacle(), None);
	let same = once
		.clone()
		.learned(&ring(Outcome::Failed), Outcome::Failed, "wrong");
	assert!(!same.is_doubted);
	assert_eq!(same.obstacle(), None);
	let twice = once.learned(&ring(Outcome::Failed), Outcome::Passed, "wrong");
	assert_eq!(twice.obstacle(), Some(CAUSE));
}

#[test]
fn only_a_pass_proves_that_a_refused_ring_is_harmless() {
	let failed = WatchMemory::default().learned(&ring(Outcome::Failed), Outcome::Failed, "wrong");
	assert!(failed.harmless_set.is_empty());
	let passed = failed.learned(&ring(Outcome::Passed), Outcome::Passed, "wrong");
	assert_eq!(passed.harmless_set, BTreeSet::from(["node".to_owned()]));
	let again = passed.learned(&ring(Outcome::Failed), Outcome::Failed, "wrong");
	assert!(!again.harmless_set.is_empty());
}

#[test]
fn failure_with_the_same_text_is_known_until_the_check_passes() {
	let learned =
		|text| WatchMemory::default().learned(&ring(Outcome::Failed), Outcome::Failed, text);
	let known = learned("wrong");
	assert!(known.is_known_failure("wrong"));
	assert!(!known.is_known_failure("other"));
	assert!(!learned("other").is_known_failure("other"));
	assert!(!learned("other").is_known_failure("wrong"));
	let passed = known.learned(&ring(Outcome::Passed), Outcome::Passed, "");
	assert!(!passed.is_known_failure("wrong"));
	assert!(!passed.is_known_failure(""));
}
