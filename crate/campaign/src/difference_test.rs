use crate::answer::{Answer, AnsweredCheck, Status};
use crate::difference::{Difference, difference_list};
use crate::difference_kind::DifferenceKind;
use crate::plain_verdict::PlainVerdict;
use crate::step::Question;
use crate::test_support::{answered, failed_end, passed_end, plan};
use crate::truth::{PlainEnd, PlainMap};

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
fn a_refusal_with_a_reason_is_told_and_hides_no_wrong_pass() {
	let refused = Answer {
		refusal: Some("compiled by nothing: src/idle.rs".to_owned()),
		..answer(false, vec![answered(Status::Passed, &[])])
	};
	let found = compared(Question::Full, &refused, &passed_end());
	assert_eq!(found.len(), 1, "{found:?}");
	assert_eq!(found[0].kind, DifferenceKind::Refused);
	assert_eq!(found[0].detail, "compiled by nothing: src/idle.rs");
	assert_eq!(
		kind_list(&refused, &failed_end(&["a::one"])),
		[DifferenceKind::WrongPass, DifferenceKind::NoVerdict]
	);
}

#[test]
fn a_red_answer_without_room_is_never_the_fault_of_the_plain_command() {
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
		[DifferenceKind::NoRoom]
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
		[DifferenceKind::NoVerdict, DifferenceKind::NoPlain]
	);
	let red_map = PlainMap::from([("suite".to_owned(), failed_end(&[]))]);
	let found = difference_list(&plan("cargo"), Question::Staged, &green, &red_map, &red_map);
	assert_eq!(found[0].kind, DifferenceKind::RedBase);
}

#[test]
fn a_red_check_the_plan_has_no_plain_command_for_is_told() {
	let other = |status| AnsweredCheck {
		name: "style".to_owned(),
		..answered(status, &[])
	};
	for status in [Status::Broken, Status::Failed] {
		let red = answer(false, vec![answered(Status::Passed, &[]), other(status)]);
		let found = compared(Question::Full, &red, &passed_end());
		assert_eq!(found.len(), 1, "{found:?}");
		assert_eq!(found[0].kind, DifferenceKind::NoPlain);
		assert_eq!(found[0].check.as_deref(), Some("style"));
	}
	let green = answer(
		true,
		vec![answered(Status::Passed, &[]), other(Status::Passed)],
	);
	assert_eq!(kind_list(&green, &passed_end()), []);
}

#[test]
fn a_test_in_the_log_only_is_missed_where_a_finding_has_to_name_it() {
	let mut plan = plan("nextest");
	for check in plan.check.values_mut() {
		check.finding = true;
	}
	let truth = PlainMap::from([("suite".to_owned(), failed_end(&["a::one"]))]);
	let kind_list = |finding_text: &str| -> Vec<DifferenceKind> {
		let known = AnsweredCheck {
			finding_text: finding_text.to_owned(),
			..answered(Status::Failed, &["a::one"])
		};
		let red = answer(false, vec![known]);
		difference_list(&plan, Question::Full, &red, &truth, &PlainMap::new())
			.iter()
			.map(|found| found.kind)
			.collect()
	};
	assert_eq!(kind_list(""), [DifferenceKind::MissedTest]);
	assert_eq!(kind_list("b::a::one: odd"), [DifferenceKind::MissedTest]);
	assert_eq!(kind_list("a::one::more: odd"), [DifferenceKind::MissedTest]);
	assert_eq!(kind_list("a::one: Output mismatch."), []);
}

#[test]
fn ok_for_a_plain_command_that_never_ends_is_told() {
	let late = PlainEnd {
		verdict: PlainVerdict::Late,
		..passed_end()
	};
	let green = answer(true, vec![answered(Status::Passed, &[])]);
	assert_eq!(kind_list(&green, &late), [DifferenceKind::EndlessPass]);
	let red = answer(false, vec![answered(Status::Failed, &[])]);
	assert_eq!(kind_list(&red, &late), [DifferenceKind::BrokenTool]);
}

#[test]
fn names_that_cannot_be_read_make_only_the_names_unknown() {
	let end = PlainEnd {
		unread_count: 2,
		..failed_end(&["a::one"])
	};
	let green = answer(true, vec![answered(Status::Passed, &[])]);
	assert_eq!(kind_list(&green, &end), [DifferenceKind::WrongPass]);
	let red = answer(false, vec![answered(Status::Failed, &["a::two"])]);
	let found = compared(Question::Full, &red, &end);
	assert_eq!(found.len(), 1, "{found:?}");
	assert_eq!(found[0].kind, DifferenceKind::BrokenTool);
	assert_eq!(found[0].detail, "3 failing tests, 1 of them can be read");
}

#[test]
fn a_report_that_cannot_be_read_hides_no_wrong_pass_of_a_commit() {
	let of = |passed| Answer {
		trouble: Some("no readable document".to_owned()),
		..answer(passed, Vec::new())
	};
	let kind_list = |question, passed, end: &PlainEnd| -> Vec<DifferenceKind> {
		compared(question, &of(passed), end)
			.iter()
			.map(|found| found.kind)
			.collect()
	};
	let (red, green) = (failed_end(&["a::one"]), passed_end());
	assert_eq!(
		kind_list(Question::Commit, true, &red),
		[DifferenceKind::WrongPass, DifferenceKind::NoAnswer]
	);
	for (question, passed) in [
		(Question::Commit, true),
		(Question::Commit, false),
		(Question::Full, true),
	] {
		assert_eq!(
			kind_list(question, passed, &green),
			[DifferenceKind::NoAnswer]
		);
	}
}
