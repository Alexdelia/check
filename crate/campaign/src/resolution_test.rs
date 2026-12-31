use crate::answer::{Answer, AnsweredCheck, Status};
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::resolution::unblamed;
use crate::test_support::answered;

fn blamed(kind: DifferenceKind, test: &[&str]) -> Difference {
	Difference::new(kind, Some("suite"), "KO".to_owned())
		.with_test(test.iter().map(ToString::to_string).collect())
}

fn forced(check: AnsweredCheck) -> Answer {
	Answer {
		check: vec![check],
		..Answer::default()
	}
}

#[test]
fn a_blame_that_force_does_not_repeat_is_not_steady() {
	let green = forced(answered(Status::Passed, &[]));
	for kind in [DifferenceKind::FalseFail, DifferenceKind::FalseTest] {
		let (judged, gone) = unblamed(blamed(kind, &["a"]), &green);
		assert_eq!(judged.kind, DifferenceKind::Unsteady);
		assert!(judged.detail.contains(kind.text()), "{judged:?}");
		assert_eq!(gone, ["a"]);
	}
	let again = forced(answered(Status::Failed, &["b"]));
	let (judged, gone) = unblamed(blamed(DifferenceKind::FalseTest, &["a", "b"]), &again);
	assert_eq!(judged.kind, DifferenceKind::FalseTest);
	assert_eq!(
		(judged.test, gone),
		(vec!["b".to_owned()], vec!["a".to_owned()])
	);
}

#[test]
fn a_stored_blame_and_a_wrong_pass_are_never_excused() {
	let green = forced(answered(Status::Passed, &[]));
	let stored = Difference {
		is_stored: true,
		..blamed(DifferenceKind::FalseFail, &["a"])
	};
	assert_eq!(unblamed(stored.clone(), &green).0, stored);
	for kind in [DifferenceKind::WrongPass, DifferenceKind::MissedTest] {
		assert_eq!(
			unblamed(blamed(kind, &["a"]), &green).0,
			blamed(kind, &["a"])
		);
	}
	let nameless = blamed(DifferenceKind::FalseFail, &[]);
	assert_eq!(unblamed(nameless.clone(), &green).0, nameless);
	let silent = Answer::default();
	let known = blamed(DifferenceKind::FalseFail, &["a"]);
	assert_eq!(unblamed(known.clone(), &silent).0, known);
}
