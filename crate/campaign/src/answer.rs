use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::difference::LATE;
use crate::document::Document;
use crate::plan::Plan;
use crate::runner::Ended;

const PATH_MARK: &str = "::";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
	Broken,
	Failed,
	NotRun,
	Passed,
	Planned,
	Skipped,
	Waiting,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Answer {
	pub check: Vec<AnsweredCheck>,
	pub code: Option<i32>,
	pub cpu_ms: u64,
	pub passed: bool,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub raw: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub refusal: Option<String>,
	pub start_map: BTreeMap<String, u64>,
	pub trouble: Option<String>,
	pub wall_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AnsweredCheck {
	pub cached: bool,
	pub failed: Vec<String>,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub finding_text: String,
	#[serde(default)]
	pub log_only: Vec<String>,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub log_text: String,
	pub message: Option<String>,
	pub name: String,
	pub reason: Option<String>,
	pub run: u64,
	pub status: Status,
	pub test_run: Option<u64>,
	pub total: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NameSource {
	Finding,
	FindingOrLog,
}

impl Answer {
	pub(crate) fn bare(&self) -> Self {
		Self {
			check: self.check.iter().map(AnsweredCheck::bare).collect(),
			raw: String::new(),
			..self.clone()
		}
	}

	pub(crate) fn full_ms(&self) -> Option<u64> {
		self.check
			.iter()
			.any(|check| !check.cached && check.run > 0)
			.then_some(self.wall_ms)
	}

	pub(crate) fn of(ended: &Ended, plan: &Plan) -> Self {
		let bare = Self {
			code: ended.code,
			cpu_ms: ended.cpu_ms,
			passed: ended.passed(),
			raw: ended.text(),
			wall_ms: ended.wall_ms,
			..Self::default()
		};
		if ended.is_late {
			return bare.with_trouble(LATE.to_owned());
		}
		if ended.code.is_none() {
			return bare.with_trouble("killed by a signal".to_owned());
		}
		match serde_json::from_slice::<Document>(&ended.output) {
			Ok(document) => bare.with_document(document, plan),
			Err(error) => bare.with_trouble(format!("no readable document: {error}")),
		}
	}

	pub(crate) fn of_commit(commit: &Ended, report: &Ended, plan: &Plan) -> Self {
		let bare = Self {
			code: commit.code,
			cpu_ms: commit.cpu_ms,
			passed: commit.passed(),
			raw: [commit.text(), report.text()].join("\n"),
			wall_ms: commit.wall_ms,
			..Self::default()
		};
		if commit.is_late {
			return bare.with_trouble(LATE.to_owned());
		}
		if commit.code.is_none() {
			return bare.with_trouble("killed by a signal".to_owned());
		}
		match serde_json::from_slice::<Document>(&report.output) {
			Ok(document) if report.passed() => Self {
				refusal: document.refusal(),
				trouble: document.trouble(),
				check: document.answered_list(plan),
				..bare
			},
			Ok(document) => bare.with_trouble(format!(
				"`check report` ended with {code}: {reason}",
				code = code_text(report),
				reason = document.trouble().unwrap_or_else(|| "no reason".to_owned())
			)),
			Err(error) => bare.with_trouble(format!(
				"no readable document of `check report`, {code}: {error}",
				code = code_text(report)
			)),
		}
	}

	fn with_document(self, document: Document, plan: &Plan) -> Self {
		let passed = document.passed();
		let trouble = if passed == self.passed {
			document.trouble()
		} else {
			Some(format!(
				"exit {code} and `passed: {passed}` contradict each other",
				code = self.code.unwrap_or_default()
			))
		};
		Self {
			refusal: document.refusal(),
			check: document.answered_list(plan),
			trouble,
			..self
		}
	}

	fn with_trouble(self, trouble: String) -> Self {
		Self {
			trouble: Some(trouble),
			..self
		}
	}
}

impl AnsweredCheck {
	fn bare(&self) -> Self {
		Self {
			finding_text: String::new(),
			log_text: String::new(),
			..self.clone()
		}
	}

	pub(crate) const fn is_red(&self) -> bool {
		matches!(self.status, Status::Broken | Status::Failed)
	}

	pub(crate) fn named_count(&self, test: &str, source: NameSource) -> usize {
		let in_finding = word_count(&self.finding_text, test);
		match source {
			NameSource::Finding => in_finding,
			NameSource::FindingOrLog => {
				let in_log = self.failed.iter().filter(|name| *name == test).count();
				in_log.max(in_finding)
			}
		}
	}
}

fn code_text(ended: &Ended) -> String {
	ended.code.map_or_else(
		|| "killed by a signal".to_owned(),
		|code| format!("exit {code}"),
	)
}

pub(crate) fn word_count(text: &str, word: &str) -> usize {
	let is_letter = |character: char| character.is_alphanumeric() || character == '_';
	if word.is_empty() {
		return 0;
	}
	text.match_indices(word)
		.filter(|(at, found)| {
			let before = text.get(..*at).unwrap_or_default();
			let after = text
				.get(at.saturating_add(found.len())..)
				.unwrap_or_default();
			!before.ends_with(is_letter)
				&& !before.ends_with(PATH_MARK)
				&& !after.starts_with(is_letter)
				&& !after.starts_with(PATH_MARK)
		})
		.count()
}
