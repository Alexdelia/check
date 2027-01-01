use std::fs;

use serde::Deserialize;
use serde_json::Value;

use crate::answer::{AnsweredCheck, Status, word_count};
use crate::plan::Plan;
use crate::reader::{Reader, Reading};

#[derive(Debug, Deserialize)]
pub(crate) struct Document {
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

impl Document {
	pub(crate) fn answered_list(self, plan: &Plan) -> Vec<AnsweredCheck> {
		self.check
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

	fn error_text(&self) -> Option<String> {
		let error = self.error.as_ref()?;
		Some(
			error
				.get("message")
				.and_then(Value::as_str)
				.map_or_else(|| error.to_string(), ToOwned::to_owned),
		)
	}

	pub(crate) const fn passed(&self) -> bool {
		self.passed
	}

	pub(crate) fn refusal(&self) -> Option<String> {
		self.error_text().filter(|_| !self.check.is_empty())
	}

	pub(crate) fn trouble(&self) -> Option<String> {
		self.error_text().filter(|_| self.check.is_empty())
	}
}

impl DocumentCheck {
	fn answered(self, reader: Reader) -> AnsweredCheck {
		let log_text = self
			.log
			.as_ref()
			.and_then(|path| fs::read(path).ok())
			.map(|byte_list| String::from_utf8_lossy(&byte_list).into_owned());
		let reading = log_text
			.as_deref()
			.map_or_else(Reading::default, |text| reader.read_log(text));
		let finding_text = self
			.finding
			.iter()
			.map(finding_text)
			.collect::<Vec<_>>()
			.join("\n");
		let known = if self.status == Status::Failed {
			reading.failed
		} else {
			Vec::new()
		};
		AnsweredCheck {
			cached: self.cached,
			log_only: known
				.iter()
				.filter(|test| word_count(&finding_text, test) == 0)
				.cloned()
				.collect(),
			failed: known,
			finding_text,
			log_text: log_text.unwrap_or_default(),
			message: self.message,
			name: self.name,
			reason: self.reason,
			run: self.unit.run,
			status: self.status,
			test_run: if self.cached {
				Some(0)
			} else {
				reading.test_count
			},
			total: self.unit.total,
		}
	}
}

fn finding_text(finding: &Value) -> String {
	["path", "code", "message", "detail"]
		.iter()
		.filter_map(|key| finding.get(key).and_then(Value::as_str))
		.collect::<Vec<_>>()
		.join("\n")
}
