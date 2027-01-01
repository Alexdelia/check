use std::collections::BTreeSet;
use std::slice::from_ref;

use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::plain_verdict::PlainVerdict;
use crate::steady::{changing_set, judged_beside, steady};
use crate::test_support::{failed_end, passed_end};
use crate::truth::PlainEnd;

fn difference(kind: DifferenceKind, test: &[&str]) -> Difference {
	Difference::new(kind, Some("suite"), "OK, stored".to_owned())
		.with_test(test.iter().map(ToString::to_string).collect())
}

fn late_end() -> PlainEnd {
	PlainEnd {
		verdict: PlainVerdict::Late,
		..passed_end()
	}
}

#[test]
fn the_same_answer_3_times_keeps_the_difference() {
	let red = failed_end(&["a"]);
	let wrong = difference(DifferenceKind::WrongPass, &["a"]);
	assert_eq!(
		steady(wrong.clone(), &[red.clone(), red.clone()], Some(&red)),
		wrong
	);
}

#[test]
fn a_plain_command_that_changes_its_mind_is_named() {
	let (red, green) = (failed_end(&["a"]), passed_end());
	let judged = |same_list: &[PlainEnd], fresh| {
		steady(
			difference(DifferenceKind::WrongPass, &["a"]),
			same_list,
			fresh,
		)
		.kind
	};
	let twice = [red.clone(), red.clone()];
	assert_eq!(
		judged(&[red.clone(), green.clone()], Some(&red)),
		DifferenceKind::FlakyTruth
	);
	assert_eq!(judged(&twice, Some(&green)), DifferenceKind::StaleTruth);
	assert_eq!(
		judged(&[twice.as_slice(), from_ref(&green)].concat(), None),
		DifferenceKind::FlakyTruth
	);
	let blamed = steady(
		difference(DifferenceKind::FalseFail, &[]),
		&[green.clone(), failed_end(&["a"])],
		Some(&green),
	);
	assert_eq!(blamed.kind, DifferenceKind::FlakyTruth);
	let broken = PlainEnd {
		verdict: PlainVerdict::Broken("exit 127".to_owned()),
		..passed_end()
	};
	assert_eq!(judged(&twice, Some(&broken)), DifferenceKind::BrokenTool);
}

#[test]
fn only_a_test_that_fails_each_time_counts_as_forgotten() {
	let (both, one) = (failed_end(&["a", "b"]), failed_end(&["a"]));
	let some = [both.clone(), one.clone()];
	let missed = difference(DifferenceKind::MissedTest, &["a", "b"]);
	assert_eq!(steady(missed, &some, Some(&both)).test, ["a"]);
	let flaky = difference(DifferenceKind::MissedTest, &["b"]);
	assert_eq!(
		steady(flaky, &some, Some(&both)).kind,
		DifferenceKind::FlakyTruth
	);
	let blamed = difference(DifferenceKind::FalseTest, &["b", "c"]);
	assert_eq!(steady(blamed, &[one.clone(), one], Some(&both)).test, ["c"]);
}

#[test]
fn red_3_times_against_ok_is_a_wrong_pass_whatever_the_tests_are_called() {
	let end_list = ["a 1", "a 2", "a 3"].map(|name| failed_end(&[name]));
	let [first, second, third] = &end_list;
	let wrong = difference(DifferenceKind::WrongPass, &["a 1"]);
	assert_eq!(
		steady(wrong.clone(), &[first.clone(), second.clone()], Some(third)),
		wrong
	);
}

#[test]
fn a_stored_blame_of_a_random_test_is_not_judged() {
	let flaky_set = BTreeSet::from(["shaky".to_owned()]);
	let of = |kind, test: &[&str], is_stored| {
		judged_beside(
			Difference {
				is_stored,
				..difference(kind, test)
			},
			&flaky_set,
		)
	};
	let excused = of(DifferenceKind::FalseTest, &["shaky"], true);
	assert_eq!(excused.kind, DifferenceKind::Unsteady);
	let mixed = of(DifferenceKind::FalseTest, &["shaky", "other"], true);
	assert_eq!(
		(mixed.kind, mixed.test),
		(DifferenceKind::FalseTest, vec!["other".to_owned()])
	);
	for (kind, test, is_stored) in [
		(DifferenceKind::FalseTest, ["shaky"].as_slice(), false),
		(DifferenceKind::FalseFail, [].as_slice(), true),
		(DifferenceKind::WrongPass, ["shaky"].as_slice(), true),
		(DifferenceKind::MissedTest, ["shaky"].as_slice(), true),
	] {
		assert_eq!(of(kind, test, is_stored).kind, kind);
	}
}

#[test]
fn a_plain_command_that_never_ends_is_no_reason_for_ok() {
	let (late, red, green) = (late_end(), failed_end(&["a"]), passed_end());
	let endless = difference(DifferenceKind::EndlessPass, &[]);
	let wrong = difference(DifferenceKind::WrongPass, &["a"]);
	for (known, first, again, fresh) in [
		(&endless, &late, &late, &late),
		(&endless, &late, &red, &late),
		(&wrong, &red, &late, &red),
	] {
		let same_list = [first.clone(), again.clone()];
		assert_eq!(&steady(known.clone(), &same_list, Some(fresh)), known);
	}
	let kind = |again: &PlainEnd, fresh| {
		let same_list = [late.clone(), again.clone()];
		steady(endless.clone(), &same_list, Some(fresh)).kind
	};
	assert_eq!(kind(&green, &late), DifferenceKind::FlakyTruth);
	assert_eq!(kind(&late, &green), DifferenceKind::StaleTruth);
	let missed = difference(DifferenceKind::MissedTest, &["a"]);
	assert_eq!(
		steady(missed, &[red.clone(), late.clone()], Some(&red)).kind,
		DifferenceKind::BrokenTool
	);
}

#[test]
fn only_a_run_that_was_judged_shows_a_test_as_random() {
	let (red, green) = (failed_end(&["a"]), passed_end());
	let broken = PlainEnd {
		verdict: PlainVerdict::Broken("exit 127".to_owned()),
		..passed_end()
	};
	let unread = PlainEnd {
		unread_count: 1,
		..failed_end(&["b"])
	};
	let none = BTreeSet::new();
	assert_eq!(
		changing_set(&[red.clone(), broken, late_end(), unread, red.clone()]),
		none
	);
	assert_eq!(
		changing_set(&[red, green]),
		BTreeSet::from(["a".to_owned()])
	);
}
