use crate::difference::{Difference, DifferenceKind};
use crate::resolution::steady;
use crate::test_support::{failed_end, passed_end};
use crate::truth::{PlainEnd, PlainVerdict};

fn difference(kind: DifferenceKind, test: &[&str]) -> Difference {
	Difference::new(kind, Some("suite"), "OK, stored".to_owned())
		.with_test(test.iter().map(ToString::to_string).collect())
}

#[test]
fn the_same_answer_3_times_keeps_the_difference() {
	let red = failed_end(&["a"]);
	let wrong = difference(DifferenceKind::WrongPass, &["a"]);
	assert_eq!(steady(wrong.clone(), [&red, &red, &red]), wrong);
}

#[test]
fn a_plain_command_that_changes_its_mind_is_named() {
	let (red, green) = (failed_end(&["a"]), passed_end());
	let judged = |end_list| steady(difference(DifferenceKind::WrongPass, &["a"]), end_list).kind;
	assert_eq!(judged([&red, &green, &red]), DifferenceKind::FlakyTruth);
	assert_eq!(judged([&red, &red, &green]), DifferenceKind::StaleTruth);
	let blamed = steady(
		difference(DifferenceKind::FalseFail, &[]),
		[&green, &red, &green],
	);
	assert_eq!(blamed.kind, DifferenceKind::FlakyTruth);
	let broken = PlainEnd {
		verdict: PlainVerdict::Broken("exit 127".to_owned()),
		..passed_end()
	};
	assert_eq!(judged([&red, &red, &broken]), DifferenceKind::BrokenTool);
}

#[test]
fn only_a_test_that_fails_each_time_counts_as_forgotten() {
	let (both, one) = (failed_end(&["a", "b"]), failed_end(&["a"]));
	let missed = difference(DifferenceKind::MissedTest, &["a", "b"]);
	assert_eq!(steady(missed, [&both, &one, &both]).test, ["a"]);
	let flaky = difference(DifferenceKind::MissedTest, &["b"]);
	assert_eq!(
		steady(flaky, [&both, &one, &both]).kind,
		DifferenceKind::FlakyTruth
	);
	let blamed = difference(DifferenceKind::FalseTest, &["b", "c"]);
	assert_eq!(steady(blamed, [&one, &one, &both]).test, ["c"]);
}
