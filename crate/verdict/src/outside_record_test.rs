use crate::test_support::{NOW, Scratch, key};
use crate::{JudgedChange, OutsideInput, OutsideRecord};

fn change(base: &str, touched_list: &[&str]) -> JudgedChange {
	JudgedChange {
		base: base.to_owned(),
		touched_set: touched_list.iter().map(|&name| name.to_owned()).collect(),
	}
}

fn seen(name: &str, is_disk_only: bool) -> OutsideInput {
	let mut input = OutsideInput::default();
	input.insert(name.to_owned(), is_disk_only);
	input
}

#[test]
fn last_record_of_a_work_is_kept() {
	let scratch = Scratch::new();
	let work = key("work");
	let store = scratch.store();
	assert_eq!(
		store.outside_record(&work).unwrap(),
		OutsideRecord::default()
	);

	let first = OutsideRecord::default().with(&seen("a", false));
	let second = first.clone().passed(&change("base", &["x"]), true);
	for record in [first, second] {
		store.keep_outside_record(&work, &record, NOW).unwrap();
		assert_eq!(store.outside_record(&work).unwrap(), record);
	}
}

#[test]
fn pass_answers_for_every_change_that_leaves_out_no_more() {
	let nothing = OutsideInput::default();
	let lost = OutsideRecord::default().with(&seen("a", false));
	let judged = change("base", &["x"]);
	assert!(lost.is_lost(&nothing, Some(&judged), true));
	assert!(!lost.is_lost(&seen("a", true), Some(&judged), true));

	let passed = lost.passed(&judged, true);

	for (other, is_lost) in [
		(change("base", &["x"]), false),
		(change("base", &["x", "y"]), false),
		(change("base", &[]), true),
		(change("base", &["y"]), true),
		(change("other", &["x"]), true),
	] {
		assert_eq!(
			passed.is_lost(&nothing, Some(&other), true),
			is_lost,
			"{other:?}"
		);
	}
	assert!(passed.is_lost(&nothing, None, true));
	let again = passed.with(&seen("a", false));
	assert!(again.is_lost(&nothing, Some(&judged), true));
}

#[test]
fn pass_of_a_commit_says_nothing_about_the_disk() {
	let nothing = OutsideInput::default();
	let judged = change("base", &[]);
	let lost = OutsideRecord::default().with(&seen("a", true));
	assert!(!lost.is_lost(&nothing, Some(&judged), false));

	let passed = lost.passed(&judged, false);
	assert!(passed.is_lost(&nothing, Some(&judged), true));
	assert!(
		!passed
			.passed(&judged, true)
			.is_lost(&nothing, Some(&judged), true)
	);
}

#[test]
fn work_that_never_lost_anything_keeps_no_pass() {
	let record = OutsideRecord::default().passed(&change("base", &["x"]), true);
	assert_eq!(record, OutsideRecord::default());
}
