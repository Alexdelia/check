use std::time::Duration;

use jiff::ToSpan as _;

use crate::test_support::{NOW, Scratch, failure, key};
use crate::{Failure, Recall, unit_key};

const DAY: Duration = Duration::from_hours(24);

#[test]
fn nothing_is_known_at_first() {
	let scratch = Scratch::new();
	assert_eq!(
		scratch.memory().recall(&key("a"), NOW).unwrap(),
		Recall::Unknown
	);
	assert_eq!(
		scratch.memory_for(DAY).recall(&key("a"), NOW).unwrap(),
		Recall::Unknown
	);
}

#[test]
fn a_pass_is_recalled_by_the_next_run() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory();
	memory.keep_pass(&[key("a"), key("b")], NOW).unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Passed);
	let next = scratch.memory();
	assert_eq!(next.recall(&key("b"), NOW).unwrap(), Recall::Passed);
	assert_eq!(next.recall(&key("c"), NOW).unwrap(), Recall::Unknown);
}

#[test]
fn a_failure_is_recalled_with_its_finding_and_text() {
	let scratch = Scratch::new();
	scratch
		.memory()
		.keep_failure(&key("a"), &failure("unused"))
		.unwrap();
	assert_eq!(
		scratch.memory().recall(&key("a"), NOW).unwrap(),
		Recall::Failed(failure("unused"))
	);
}

#[test]
fn the_last_verdict_wins_each_time_it_changes() {
	let scratch = Scratch::new();
	let unit = key("a");
	for round in ["first", "second", "third"] {
		scratch.memory().keep_pass(&[unit], NOW).unwrap();
		assert_eq!(
			scratch.memory().recall(&unit, NOW).unwrap(),
			Recall::Passed,
			"{round} pass"
		);
		scratch
			.memory()
			.keep_failure(&unit, &failure(round))
			.unwrap();
		assert_eq!(
			scratch.memory().recall(&unit, NOW).unwrap(),
			Recall::Failed(failure(round)),
			"{round} failure"
		);
	}
}

#[test]
fn a_revoked_pass_is_unknown_and_leaves_the_others() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory();
	memory.keep_pass(&[key("a"), key("b")], NOW).unwrap();
	memory.revoke(&key("a")).unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Unknown);
	assert_eq!(memory.recall(&key("b"), NOW).unwrap(), Recall::Passed);
	memory.keep_pass(&[key("a")], NOW).unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Passed);
}

#[test]
fn a_pass_left_by_a_shortened_ledger_never_answers_for_a_failure() {
	let scratch = Scratch::new();
	let unit = key("a");
	let survivor = unit_key::next_pass(&unit);
	let mut ledger = scratch.store().store().ledger(&key("identity")).unwrap();
	ledger.add(&[survivor]).unwrap();
	let mut memory = scratch.memory();
	memory.keep_pass(&[unit], NOW).unwrap();
	memory.keep_failure(&unit, &failure("late")).unwrap();
	assert_eq!(
		scratch.memory().recall(&unit, NOW).unwrap(),
		Recall::Failed(failure("late"))
	);
}

#[test]
fn a_revoked_failure_is_unknown() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory();
	memory.keep_failure(&key("a"), &Failure::default()).unwrap();
	memory.revoke(&key("a")).unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Unknown);
}

#[test]
fn a_dated_pass_is_good_until_its_limit() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory_for(DAY);
	memory.keep_pass(&[key("a")], NOW).unwrap();
	let at_limit = NOW + 24_i32.hours();
	let past_limit = at_limit + 1_i32.second();
	assert_eq!(memory.recall(&key("a"), at_limit).unwrap(), Recall::Passed);
	assert_eq!(
		memory.recall(&key("a"), past_limit).unwrap(),
		Recall::Expired
	);
	memory.keep_pass(&[key("a")], past_limit).unwrap();
	assert_eq!(
		memory.recall(&key("a"), past_limit).unwrap(),
		Recall::Passed
	);
}

#[test]
fn a_pass_dated_in_the_future_is_not_trusted() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory_for(DAY);
	memory.keep_pass(&[key("a")], NOW + 1_i32.hour()).unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Expired);
}

#[test]
fn a_dated_failure_only_drops_the_pass() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory_for(DAY);
	memory.keep_pass(&[key("a")], NOW).unwrap();
	memory
		.keep_failure(&key("a"), &failure("advisory"))
		.unwrap();
	assert_eq!(memory.recall(&key("a"), NOW).unwrap(), Recall::Unknown);
}

#[test]
fn a_pass_without_age_limit_says_nothing_to_a_dated_check() {
	let scratch = Scratch::new();
	scratch.memory().keep_pass(&[key("a")], NOW).unwrap();
	assert_eq!(
		scratch.memory_for(DAY).recall(&key("a"), NOW).unwrap(),
		Recall::Unknown
	);
}

#[test]
fn failure_of_the_machine_is_no_verdict() {
	let scratch = Scratch::new();
	let unit = key("a");
	scratch.memory().keep_pass(&[unit], NOW).unwrap();
	scratch
		.memory()
		.keep_failure(&unit, &failure("can't find crate for `std`"))
		.unwrap();
	assert_eq!(
		scratch.memory().recall(&unit, NOW).unwrap(),
		Recall::Unknown
	);
}
