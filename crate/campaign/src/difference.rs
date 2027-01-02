use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::answer::{Answer, AnsweredCheck, NameSource, Status};
use crate::difference_kind::DifferenceKind;
use crate::machine_trouble::machine_trouble;
use crate::plain_verdict::PlainVerdict;
use crate::plan::{PlainCheck, Plan};
use crate::reader::Reader;
use crate::step::Question;
use crate::truth::{PlainEnd, PlainMap};

pub(crate) const LATE: &str = "no answer in time";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Difference {
	pub check: Option<String>,
	pub detail: String,
	#[serde(default)]
	pub is_stored: bool,
	pub kind: DifferenceKind,
	pub test: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Claim {
	Broken,
	Fail,
	Fine,
	Nothing,
}

impl Difference {
	pub(crate) fn new(kind: DifferenceKind, check: Option<&str>, detail: String) -> Self {
		Self {
			check: check.map(ToOwned::to_owned),
			detail,
			is_stored: false,
			kind,
			test: Vec::new(),
		}
	}

	pub(crate) fn with_test(self, test: Vec<String>) -> Self {
		Self { test, ..self }
	}
}

fn claim(answer: &Answer, question: Question, found: Option<&AnsweredCheck>) -> Claim {
	if question == Question::Commit && answer.passed {
		return Claim::Fine;
	}
	match found.map(|check| check.status) {
		Some(Status::Broken) => Claim::Broken,
		Some(Status::Failed) => Claim::Fail,
		Some(Status::Passed | Status::Planned | Status::Skipped) => Claim::Fine,
		Some(Status::NotRun | Status::Waiting) | None if answer.passed => Claim::Fine,
		Some(Status::NotRun | Status::Waiting) | None => Claim::Nothing,
	}
}

pub(crate) fn difference_list(
	plan: &Plan,
	question: Question,
	answer: &Answer,
	truth: &PlainMap,
	head_map: &PlainMap,
) -> Vec<Difference> {
	let trouble = answer
		.trouble
		.as_ref()
		.map(|text| Difference::new(DifferenceKind::NoAnswer, None, text.clone()));
	let has_passed_commit = question == Question::Commit && answer.passed;
	if trouble.is_some() && !has_passed_commit {
		return trouble.into_iter().collect();
	}
	let mut found: Vec<Difference> = truth
		.iter()
		.flat_map(|(name, end)| {
			let is_head_red = head_map
				.get(name)
				.is_some_and(|head| head.verdict != PlainVerdict::Passed);
			if question.is_of_index() && is_head_red {
				return vec![Difference::new(
					DifferenceKind::RedBase,
					Some(name),
					"the commit below the index is red already".to_owned(),
				)];
			}
			let answered = answer.check.iter().find(|check| check.name == *name);
			compared(
				name,
				plan.check.get(name),
				end,
				claim(answer, question, answered),
				answered,
			)
		})
		.collect();
	found.extend(trouble);
	found.extend(without_plain(answer, truth));
	found.extend(contradiction(question, answer, truth));
	found
}

fn compared(
	name: &str,
	plain: Option<&PlainCheck>,
	end: &PlainEnd,
	claim: Claim,
	answered: Option<&AnsweredCheck>,
) -> Vec<Difference> {
	let one = |kind, detail| {
		vec![Difference {
			is_stored: answered.is_some_and(|check| check.cached),
			..Difference::new(kind, Some(name), detail)
		}]
	};
	let failed = answered.map_or_else(Vec::new, |check| check.failed.clone());
	let told = answered.map_or_else(|| "not in the answer".to_owned(), told);
	match (&end.verdict, claim) {
		(PlainVerdict::Broken(reason), _) => one(DifferenceKind::BrokenTool, reason.clone()),
		(PlainVerdict::Late, Claim::Fine) => one(DifferenceKind::EndlessPass, told),
		(PlainVerdict::Late, Claim::Broken | Claim::Fail | Claim::Nothing) => {
			one(DifferenceKind::BrokenTool, LATE.to_owned())
		}
		(PlainVerdict::Failed, Claim::Fine) => one(DifferenceKind::WrongPass, told)
			.into_iter()
			.map(|found| found.with_test(end.failed.clone()))
			.collect(),
		(PlainVerdict::Passed, Claim::Broken | Claim::Fail) => {
			let trouble = answered
				.filter(|check| !check.cached)
				.and_then(|check| machine_trouble(&check.log_text));
			trouble
				.map_or_else(
					|| one(DifferenceKind::FalseFail, told),
					|reason| one(DifferenceKind::NoRoom, reason.to_owned()),
				)
				.into_iter()
				.map(|found| found.with_test(failed.clone()))
				.collect()
		}
		(PlainVerdict::Failed, Claim::Broken | Claim::Nothing) => {
			one(DifferenceKind::NoVerdict, told)
		}
		(PlainVerdict::Failed, Claim::Fail) => plain
			.filter(|known| known.reader != Reader::Exit)
			.zip(answered)
			.map_or_else(Vec::new, |(known, check)| {
				if end.unread_count == 0 {
					test_difference_list(name, end, check, known.name_source())
				} else {
					one(DifferenceKind::BrokenTool, unread_text(end))
				}
			}),
		(PlainVerdict::Passed, Claim::Fine | Claim::Nothing) => Vec::new(),
	}
}

fn contradiction(question: Question, answer: &Answer, truth: &PlainMap) -> Option<Difference> {
	let red_list: Vec<&str> = answer
		.check
		.iter()
		.filter(|check| check.is_red())
		.map(|check| check.name.as_str())
		.collect();
	if answer.passed && !red_list.is_empty() {
		return Some(Difference::new(
			DifferenceKind::Contradiction,
			None,
			format!("passed with KO: {name}", name = red_list.join(", ")),
		));
	}
	let is_all_fine = truth
		.values()
		.all(|end| end.verdict == PlainVerdict::Passed);
	if answer.passed || !red_list.is_empty() {
		return None;
	}
	if let Some(reason) = answer.refusal.as_ref().filter(|_| is_all_fine) {
		return Some(Difference::new(
			DifferenceKind::Refused,
			None,
			reason.clone(),
		));
	}
	let detail = format!(
		"{question} is red, no check says why",
		question = question.text()
	);
	Some(if is_all_fine {
		Difference::new(DifferenceKind::FalseFail, None, detail)
	} else {
		Difference::new(DifferenceKind::NoVerdict, None, detail)
	})
}

fn test_difference_list(
	name: &str,
	end: &PlainEnd,
	check: &AnsweredCheck,
	source: NameSource,
) -> Vec<Difference> {
	let known_set: BTreeSet<&String> = end.failed.iter().collect();
	let missed: Vec<String> = known_set
		.iter()
		.filter(|test| {
			let wanted = end.failed.iter().filter(|known| known == *test).count();
			check.named_count(test, source) < wanted
		})
		.map(|test| (*test).clone())
		.collect();
	let blamed: Vec<String> = check
		.failed
		.iter()
		.filter(|test| !known_set.contains(test))
		.cloned()
		.collect();
	[
		(DifferenceKind::MissedTest, missed),
		(DifferenceKind::FalseTest, blamed),
	]
	.into_iter()
	.filter(|(_, test)| !test.is_empty())
	.map(|(kind, test)| Difference {
		is_stored: check.cached,
		..Difference::new(kind, Some(name), told(check)).with_test(test)
	})
	.collect()
}

fn told(check: &AnsweredCheck) -> String {
	let status = match check.status {
		Status::Broken => "broken",
		Status::Failed => "KO",
		Status::NotRun => "not run",
		Status::Waiting => "waiting",
		Status::Passed => "OK",
		Status::Planned => "planned",
		Status::Skipped => "skipped",
	};
	[
		Some(status.to_owned()),
		check.cached.then(|| "stored".to_owned()),
		check.reason.clone(),
		check.message.clone(),
	]
	.into_iter()
	.flatten()
	.collect::<Vec<_>>()
	.join(", ")
}

fn unread_text(end: &PlainEnd) -> String {
	let named_count = u64::try_from(end.failed.len()).unwrap_or(u64::MAX);
	format!(
		"{count} failing tests, {named_count} of them can be read",
		count = named_count.saturating_add(end.unread_count)
	)
}

fn without_plain<'answer>(
	answer: &'answer Answer,
	truth: &'answer PlainMap,
) -> impl Iterator<Item = Difference> + 'answer {
	answer
		.check
		.iter()
		.filter(|check| check.is_red() && !truth.contains_key(&check.name))
		.map(|check| Difference::new(DifferenceKind::NoPlain, Some(&check.name), told(check)))
}
