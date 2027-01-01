use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use finding::Finding;
use verdict::{FailedUnit, Failure, JudgeEnd, Judgment, Subject};

use crate::{FileChange, PolicyRewrite, Rewrite};

#[derive(Debug)]
pub(crate) struct Sight<'task> {
	pub change: Option<FileChange>,
	pub duration: Duration,
	pub finding_list: Vec<Finding>,
	pub is_proven: bool,
	pub path: &'task Path,
	pub task: usize,
}

#[derive(Debug, Default)]
pub(crate) struct PolicyLedger {
	change_list: Vec<FileChange>,
	duration: Duration,
	failed_list: Vec<FailedUnit>,
	passed_list: Vec<Subject>,
}

impl PolicyLedger {
	pub(crate) fn add(&mut self, sight: Sight<'_>) {
		self.duration = self.duration.saturating_add(sight.duration);
		self.change_list.extend(sight.change);
		let subject = Subject::File(sight.path.to_path_buf());
		if sight.finding_list.is_empty() {
			self.passed_list.push(subject);
		} else {
			self.failed_list.push(FailedUnit {
				failure: Failure {
					text: finding_text(&sight.finding_list),
					finding_list: sight.finding_list,
					..Failure::default()
				},
				group: Arc::default(),
				is_proven: sight.is_proven,
				subject,
			});
		}
	}

	pub(crate) fn finish(self) -> PolicyRewrite {
		PolicyRewrite {
			duration: self.duration,
			rewrite: Rewrite {
				change_list: self.change_list,
				judgment: Judgment {
					end: JudgeEnd::Judged,
					left_out_map: BTreeMap::new(),
					note: None,
					passed_list: self.passed_list,
					remark_list: Vec::new(),
					text: self
						.failed_list
						.iter()
						.map(|unit| unit.failure.text.as_str())
						.collect::<Vec<_>>()
						.join("\n"),
					failed_list: self.failed_list,
				},
			},
		}
	}
}

fn finding_line(finding: &Finding) -> String {
	let code = finding
		.code
		.as_ref()
		.map_or_default(|code| format!(" [{code}]"));
	format!(
		"{place}: {message}{code}",
		message = finding.message,
		place = finding.place()
	)
}

fn finding_text(finding_list: &[Finding]) -> String {
	finding_list
		.iter()
		.map(finding_line)
		.collect::<Vec<_>>()
		.join("\n")
}
