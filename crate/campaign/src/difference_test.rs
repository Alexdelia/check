use crate::answer::{Answer, AnsweredCheck, Status};
use crate::difference::{Difference, DifferenceKind, difference_list};
use crate::step::Question;
use crate::test_support::{answered, failed_end, passed_end, plan};
use crate::truth::{PlainEnd, PlainMap, PlainVerdict};

fn answer(passed: bool, check: Vec<AnsweredCheck>) -> Answer {
	Answer {
		check,
		passed,
		..Answer::default()
	}
}

fn compared(question: Question, answer: &Answer, end: &PlainEnd) -> Vec<Difference> {
	let truth = PlainMap::from([("suite".to_owned(), end.clone())]);
	let head = PlainMap::from([("suite".to_owned(), passed_end())]);
	difference_list(&plan("cargo"), question, answer, &truth, &head)
}

fn kind_list(answer: &Answer, end: &PlainEnd) -> Vec<DifferenceKind> {
	compared(Question::Full, answer, end)
		.iter()
		.map(|found| found.kind)
		.collect()
}

#[test]
fn every_way_to_say_ok_about_a_red_suite_is_a_wrong_pass() {
	let end = failed_end(&["a::one"]);
	for status in [Status::Passed, Status::Planned, Status::Skipped] {
		for passed in [true, false] {
			let found = kind_list(&answer(passed, vec![answered(status, &[])]), &end);
			assert!(found.contains(&DifferenceKind::WrongPass), "{status:?}");
		}
	}
	assert_eq!(
		kind_list(&answer(true, vec![answered(Status::NotRun, &[])]), &end),
		[DifferenceKind::WrongPass]
	);
	assert_eq!(
		kind_list(&answer(true, Vec::new()), &end),
		[DifferenceKind::WrongPass]
	);
	assert_eq!(
		compared(Question::Commit, &answer(true, Vec::new()), &end)[0].test,
		["a::one"]
	);
}

#[test]
fn a_red_answer_about_a_green_suite_is_a_false_ko() {
	for status in [Status::Broken, Status::Failed] {
		assert_eq!(
			kind_list(&answer(false, vec![answered(status, &[])]), &passed_end()),
			[DifferenceKind::FalseFail]
		);
	}
	assert_eq!(
		kind_list(&answer(false, Vec::new()), &passed_end()),
		[DifferenceKind::FalseFail]
	);
}

#[test]
fn a_machine_without_room_is_not_the_fault_of_the_checker() {
	let crowded = AnsweredCheck {
		log_text: "bash: fork: Resource temporarily unavailable\n".to_owned(),
		..answered(Status::Failed, &[])
	};
	let stored = AnsweredCheck {
		cached: true,
		..crowded.clone()
	};
	assert_eq!(
		kind_list(&answer(false, vec![crowded]), &passed_end()),
		[DifferenceKind::BrokenTool]
	);
	assert_eq!(
		kind_list(&answer(false, vec![stored]), &passed_end()),
		[DifferenceKind::FalseFail]
	);
}

#[test]
fn the_same_answer_is_no_difference() {
	let end = failed_end(&["a::one", "a::one", "a::two"]);
	let same = answered(Status::Failed, &["a::one", "a::one", "a::two"]);
	assert_eq!(kind_list(&answer(false, vec![same]), &end), []);
	let green = answer(true, vec![answered(Status::Passed, &[])]);
	assert_eq!(kind_list(&green, &passed_end()), []);
}

#[test]
fn each_failing_test_has_to_be_named_as_often_as_it_fails() {
	let end = failed_end(&["a::one", "a::one", "a::two"]);
	let fewer = answered(Status::Failed, &["a::one", "a::six"]);
	let found = compared(Question::Full, &answer(false, vec![fewer]), &end);
	assert_eq!(found[0].kind, DifferenceKind::MissedTest);
	assert_eq!(found[0].test, ["a::one", "a::two"]);
	assert_eq!(found[1].kind, DifferenceKind::FalseTest);
	assert_eq!(found[1].test, ["a::six"]);
}

#[test]
fn an_answer_against_itself_is_told() {
	let red = answer(true, vec![answered(Status::Failed, &["a::one"])]);
	assert_eq!(
		kind_list(&red, &failed_end(&["a::one"])),
		[DifferenceKind::Contradiction]
	);
	let trouble = Answer {
		trouble: Some("no answer in time".to_owned()),
		..Answer::default()
	};
	assert_eq!(
		kind_list(&trouble, &passed_end()),
		[DifferenceKind::NoAnswer]
	);
}

#[test]
fn what_cannot_be_judged_is_told_too() {
	let broken = PlainEnd {
		verdict: PlainVerdict::Broken("exit 127".to_owned()),
		..passed_end()
	};
	let green = answer(true, vec![answered(Status::Passed, &[])]);
	assert_eq!(kind_list(&green, &broken), [DifferenceKind::BrokenTool]);
	let stopped = answer(
		false,
		vec![AnsweredCheck {
			name: "other".to_owned(),
			..answered(Status::Failed, &[])
		}],
	);
	assert_eq!(
		kind_list(&stopped, &failed_end(&[])),
		[DifferenceKind::NoVerdict]
	);
	let red_map = PlainMap::from([("suite".to_owned(), failed_end(&[]))]);
	let found = difference_list(&plan("cargo"), Question::Staged, &green, &red_map, &red_map);
	assert_eq!(found[0].kind, DifferenceKind::RedBase);
}
