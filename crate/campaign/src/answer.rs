use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::plan::Plan;
use crate::reader::{Reader, Reading};
use crate::runner::Ended;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
	Broken,
	Failed,
	NotRun,
	Passed,
	Planned,
	Skipped,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Answer {
	pub check: Vec<AnsweredCheck>,
	pub code: Option<i32>,
	pub cpu_ms: u64,
	pub passed: bool,
	#[serde(skip)]
	pub raw: String,
	pub start_map: BTreeMap<String, u64>,
	pub trouble: Option<String>,
	pub wall_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AnsweredCheck {
	pub cached: bool,
	pub failed: Vec<String>,
	#[serde(skip)]
	pub finding_text: String,
	#[serde(skip)]
	pub log_text: String,
	pub message: Option<String>,
	pub name: String,
	pub reason: Option<String>,
	pub run: u64,
	pub status: Status,
	pub test_run: Option<u64>,
	pub total: u64,
}

#[derive(Debug, Deserialize)]
struct Document {
	check: Vec<DocumentCheck>,
	error: Option<Value>,
	passed: bool,
}

#[derive(Debug, Deserialize)]
struct DocumentCheck {
	cached: bool,
	finding: Vec<Value>,
	log: Option<String>,
	message: Option<String>,
	name: String,
	reason: Option<String>,
	status: Status,
	unit: DocumentUnit,
}

#[derive(Debug, Deserialize)]
struct DocumentUnit {
	run: u64,
	total: u64,
}

impl Answer {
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
			return bare.with_trouble("no answer in time".to_owned());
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
			return bare.with_trouble("no answer in time".to_owned());
		}
		if commit.code.is_none() {
			return bare.with_trouble("killed by a signal".to_owned());
		}
		let found = serde_json::from_slice::<Document>(&report.output).ok();
		Self {
			check: found.map_or_else(Vec::new, |document| answered_list(document.check, plan)),
			..bare
		}
	}

	fn with_document(self, document: Document, plan: &Plan) -> Self {
		let is_same = document.passed == self.passed;
		let trouble = if is_same {
			document
				.error
				.filter(|_| document.check.is_empty())
				.map(|error| {
					error
						.get("message")
						.and_then(Value::as_str)
						.map_or_else(|| error.to_string(), ToOwned::to_owned)
				})
		} else {
			Some(format!(
				"exit {code} and `passed: {passed}` contradict each other",
				code = self.code.unwrap_or_default(),
				passed = document.passed
			))
		};
		Self {
			check: answered_list(document.check, plan),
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
	pub(crate) fn named_count(&self, test: &str) -> usize {
		let in_log = self.failed.iter().filter(|name| *name == test).count();
		in_log.max(word_count(&self.finding_text, test))
	}
}

impl DocumentCheck {
	fn answered(self, reader: Reader) -> AnsweredCheck {
		let log_text = self
			.log
			.as_ref()
			.and_then(|path| fs::read(path).ok())
			.map(|byte_list| String::from_utf8_lossy(&byte_list).into_owned());
		let Reading { failed, test_count } = log_text
			.as_deref()
			.map_or_else(Reading::default, |text| reader.read_log(text));
		AnsweredCheck {
			cached: self.cached,
			failed: if self.status == Status::Failed {
				failed
			} else {
				Vec::new()
			},
			finding_text: self
				.finding
				.iter()
				.map(finding_text)
				.collect::<Vec<_>>()
				.join("\n"),
			log_text: log_text.unwrap_or_default(),
			message: self.message,
			name: self.name,
			reason: self.reason,
			run: self.unit.run,
			status: self.status,
			test_run: if self.cached { Some(0) } else { test_count },
			total: self.unit.total,
		}
	}
}

fn answered_list(check_list: Vec<DocumentCheck>, plan: &Plan) -> Vec<AnsweredCheck> {
	check_list
		.into_iter()
		.map(|found| {
			let reader = plan
				.check
				.get(&found.name)
				.map_or(Reader::Exit, |check| check.reader);
			found.answered(reader)
		})
		.collect()
}

fn finding_text(finding: &Value) -> String {
	["path", "code", "message", "detail"]
		.iter()
		.filter_map(|key| finding.get(key).and_then(Value::as_str))
		.collect::<Vec<_>>()
		.join("\n")
}

fn word_count(text: &str, word: &str) -> usize {
	let is_part = |character: char| character.is_alphanumeric() || matches!(character, '_' | ':');
	if word.is_empty() {
		return 0;
	}
	text.match_indices(word)
		.filter(|(at, found)| {
			let before = text.get(..*at).and_then(|part| part.chars().next_back());
			let after = text
				.get(at.saturating_add(found.len())..)
				.and_then(|part| part.chars().next());
			!before.is_some_and(is_part) && !after.is_some_and(is_part)
		})
		.count()
}
