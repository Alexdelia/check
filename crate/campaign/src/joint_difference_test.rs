use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::joint_difference::{is_told_as, joined};

fn wrong_pass(test: &str) -> Difference {
	Difference::new(DifferenceKind::WrongPass, Some("suite"), "OK".to_owned())
		.with_test(vec![test.to_owned()])
}

#[test]
fn the_same_difference_of_several_answers_is_1_difference() {
	let stored = Difference {
		is_stored: true,
		..wrong_pass("a")
	};
	let other_check = Difference {
		check: Some("other".to_owned()),
		..wrong_pass("a")
	};
	let other_kind = Difference {
		kind: DifferenceKind::MissedTest,
		..wrong_pass("a")
	};
	let single_list = [wrong_pass("b"), stored, other_check, other_kind];
	let all = [
		&[wrong_pass("a")],
		single_list.as_slice(),
		&[wrong_pass("a"), wrong_pass("a")],
	]
	.concat();
	let found = joined(all);
	assert_eq!(found[0].detail, "OK; in 3 answers");
	assert_eq!(found[0].test, ["a"]);
	assert_eq!(found[1..], single_list);
}

#[test]
fn what_no_check_is_named_for_is_the_same_only_with_the_same_text() {
	let trouble = |text: &str| Difference::new(DifferenceKind::NoAnswer, None, text.to_owned());
	let found = joined(vec![trouble("late"), trouble("killed"), trouble("late")]);
	assert_eq!(found, [trouble("late; in 2 answers"), trouble("killed")]);
}

#[test]
fn the_count_of_the_answers_changes_no_reason() {
	let refusal = Difference::new(DifferenceKind::Refused, None, "idle: a.rs".to_owned());
	let found = joined(vec![refusal.clone(), refusal]);
	assert!(is_told_as(&found[0].detail, "idle: a.rs"));
	assert!(is_told_as("idle: a.rs", "idle: a.rs"));
	assert!(!is_told_as(&found[0].detail, "idle: a"));
	assert!(!is_told_as(&found[0].detail, "idle: b.rs"));
}
