use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::answer::{Answer, AnsweredCheck, Status};
use crate::machine_trouble::machine_trouble;
use crate::plan::Plan;
use crate::reader::Reader;
use crate::step::Question;
use crate::truth::{PlainEnd, PlainMap, PlainVerdict};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DifferenceKind {
	BrokenTool,
	ChangedDuring,
	Contradiction,
	Damage,
	FalseFail,
	FalseTest,
	FlakyTruth,
	MissedTest,
	NoAnswer,
	NoVerdict,
	RedBase,
	StaleTruth,
	WrongPass,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Difference {
	pub check: Option<String>,
	pub detail: String,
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
			kind,
			test: Vec::new(),
		}
	}

	pub(crate) fn with_test(self, test: Vec<String>) -> Self {
		Self { test, ..self }
	}
}

impl DifferenceKind {
	pub(crate) const fn is_about_check(self) -> bool {
		!matches!(
			self,
			Self::BrokenTool
				| Self::ChangedDuring
				| Self::FlakyTruth
				| Self::RedBase
				| Self::StaleTruth
		)
	}

	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::BrokenTool => "plain command broken",
			Self::ChangedDuring => "edit during the run",
			Self::Contradiction => "contradiction",
			Self::Damage => "damage",
			Self::FalseFail => "false KO",
			Self::FalseTest => "test blamed wrongly",
			Self::FlakyTruth => "plain command flaky",
			Self::MissedTest => "test not named",
			Self::NoAnswer => "no answer",
			Self::NoVerdict => "no verdict",
			Self::RedBase => "red commit below",
			Self::StaleTruth => "plain command stale",
			Self::WrongPass => "wrong pass",
		}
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
		Some(Status::NotRun) | None if answer.passed => Claim::Fine,
		Some(Status::NotRun) | None => Claim::Nothing,
	}
}

pub(crate) fn difference_list(
	plan: &Plan,
	question: Question,
	answer: &Answer,
	truth: &PlainMap,
	head_map: &PlainMap,
) -> Vec<Difference> {
	if let Some(trouble) = &answer.trouble {
		return vec![Difference::new(
			DifferenceKind::NoAnswer,
			None,
			trouble.clone(),
		)];
	}
	let mut found: Vec<Difference> = truth
		.iter()
		.filter(|(name, _)| {
			let is_on_push = plan.check.get(*name).is_some_and(|check| check.on_push);
			!(is_on_push && question.is_of_index())
		})
		.flat_map(|(name, end)| {
			let reader = plan
				.check
				.get(name)
				.map_or(Reader::Exit, |check| check.reader);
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
				reader,
				end,
				claim(answer, question, answered),
				answered,
			)
		})
		.collect();
	found.extend(contradiction(question, answer, truth));
	found
}

fn compared(
	name: &str,
	reader: Reader,
	end: &PlainEnd,
	claim: Claim,
	answered: Option<&AnsweredCheck>,
) -> Vec<Difference> {
	let one = |kind, detail| vec![Difference::new(kind, Some(name), detail)];
	let told = answered.map_or_else(|| "not in the answer".to_owned(), told);
	match (&end.verdict, claim) {
		(PlainVerdict::Broken(reason), _) => one(DifferenceKind::BrokenTool, reason.clone()),
		(PlainVerdict::Failed, Claim::Fine) => {
			vec![
				Difference::new(DifferenceKind::WrongPass, Some(name), told)
					.with_test(end.failed.clone()),
			]
		}
		(PlainVerdict::Passed, Claim::Broken | Claim::Fail) => {
			let trouble = answered
				.filter(|check| !check.cached)
				.and_then(|check| machine_trouble(&check.log_text));
			trouble.map_or_else(
				|| one(DifferenceKind::FalseFail, told),
				|reason| one(DifferenceKind::BrokenTool, reason.to_owned()),
			)
		}
		(PlainVerdict::Failed, Claim::Broken | Claim::Nothing) => {
			one(DifferenceKind::NoVerdict, told)
		}
		(PlainVerdict::Failed, Claim::Fail) if reader != Reader::Exit => {
			answered.map_or_else(Vec::new, |check| test_difference_list(name, end, check))
		}
		(PlainVerdict::Failed, Claim::Fail)
		| (PlainVerdict::Passed, Claim::Fine | Claim::Nothing) => Vec::new(),
	}
}

fn contradiction(question: Question, answer: &Answer, truth: &PlainMap) -> Option<Difference> {
	let red_list: Vec<&str> = answer
		.check
		.iter()
		.filter(|check| matches!(check.status, Status::Broken | Status::Failed))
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

fn test_difference_list(name: &str, end: &PlainEnd, check: &AnsweredCheck) -> Vec<Difference> {
	let known_set: BTreeSet<&String> = end.failed.iter().collect();
	let missed: Vec<String> = known_set
		.iter()
		.filter(|test| {
			let wanted = end.failed.iter().filter(|known| known == *test).count();
			check.named_count(test) < wanted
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
	.map(|(kind, test)| Difference::new(kind, Some(name), told(check)).with_test(test))
	.collect()
}

fn told(check: &AnsweredCheck) -> String {
	let status = match check.status {
		Status::Broken => "broken",
		Status::Failed => "KO",
		Status::NotRun => "not run",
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
