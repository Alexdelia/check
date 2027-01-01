use std::collections::BTreeSet;

use crate::answer::{Answer, AnsweredCheck, Status};
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::random_blame::{excused, unrepeated};
use crate::test_support::answered;

fn blamed(kind: DifferenceKind, test: &[&str]) -> Difference {
	Difference::new(kind, Some("suite"), "KO".to_owned()).with_test(name_list(test))
}

fn forced(check: AnsweredCheck) -> Answer {
	Answer {
		check: vec![check],
		..Answer::default()
	}
}

fn name_list(test: &[&str]) -> Vec<String> {
	test.iter().map(ToString::to_string).collect()
}

#[test]
fn a_blame_is_excused_only_for_a_test_the_plain_command_showed_random() {
	let flaky_set = BTreeSet::from(["a".to_owned()]);
	let gone = name_list(&["a", "b"]);
	for kind in [DifferenceKind::FalseFail, DifferenceKind::FalseTest] {
		let judged = excused(blamed(kind, &["a"]), &gone, &flaky_set);
		assert_eq!(judged.kind, DifferenceKind::Unsteady);
		assert!(judged.detail.contains(kind.text()), "{judged:?}");
		assert_eq!(
			excused(blamed(kind, &["b"]), &gone, &flaky_set),
			blamed(kind, &["b"])
		);
		assert_eq!(
			excused(blamed(kind, &["a", "b"]), &gone, &flaky_set),
			blamed(kind, &["b"])
		);
		assert_eq!(
			excused(blamed(kind, &["a"]), &[], &flaky_set),
			blamed(kind, &["a"])
		);
	}
}

#[test]
fn only_a_fresh_blame_can_be_left_out_by_the_forced_run() {
	let green = forced(answered(Status::Passed, &[]));
	let fresh = blamed(DifferenceKind::FalseFail, &["a", "b"]);
	assert_eq!(unrepeated(&fresh, &green), ["a", "b"]);
	let again = forced(answered(Status::Failed, &["b"]));
	assert_eq!(unrepeated(&fresh, &again), ["a"]);
	let stored = Difference {
		is_stored: true,
		..fresh
	};
	assert_eq!(unrepeated(&stored, &green), Vec::<String>::new());
	for kind in [DifferenceKind::WrongPass, DifferenceKind::MissedTest] {
		assert_eq!(
			unrepeated(&blamed(kind, &["a"]), &green),
			Vec::<String>::new()
		);
	}
}

#[test]
fn a_forced_run_that_judged_nothing_leaves_no_test_out() {
	let fresh = blamed(DifferenceKind::FalseFail, &["a"]);
	let stored_green = AnsweredCheck {
		cached: true,
		..answered(Status::Passed, &[])
	};
	for silent in [
		Answer::default(),
		forced(stored_green),
		forced(answered(Status::Broken, &[])),
		forced(answered(Status::NotRun, &[])),
		forced(answered(Status::Skipped, &[])),
	] {
		assert_eq!(unrepeated(&fresh, &silent), Vec::<String>::new());
	}
}
