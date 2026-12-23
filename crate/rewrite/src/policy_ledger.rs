use std::path::Path;
use std::time::Duration;

use finding::Finding;
use policy::Policy;
use verdict::{FailedUnit, Failure, JudgeEnd, Judgment, Subject};

use crate::{FileChange, PolicyRewrite, Rewrite};

#[derive(Debug)]
pub(crate) struct Sight<'task> {
	pub duration: Duration,
	pub outcome: SightOutcome,
	pub path: &'task Path,
	pub task: usize,
}

#[derive(Debug)]
pub(crate) enum SightOutcome {
	Failed {
		change: Option<FileChange>,
		finding_list: Vec<Finding>,
		is_proven: bool,
	},
	Passed,
}

#[derive(Debug, Default)]
pub(crate) struct PolicyLedger {
	change_list: Vec<FileChange>,
	duration: Duration,
	failed_list: Vec<FailedUnit>,
	passed_list: Vec<Subject>,
}

impl SightOutcome {
	pub(crate) fn judged(policy: &Policy, path: &Path, content: &[u8]) -> Self {
		let finding_list = policy.judge(path, content);
		if finding_list.is_empty() {
			return Self::Passed;
		}
		Self::Failed {
			change: policy.repair(path, content).map(|repaired| FileChange {
				content: repaired,
				judged: content.to_vec(),
				path: path.to_path_buf(),
			}),
			finding_list,
			is_proven: true,
		}
	}

	pub(crate) fn unread(path: &Path, cause: &str) -> Self {
		Self::Failed {
			change: None,
			finding_list: vec![Finding::error(cause).at(path)],
			is_proven: false,
		}
	}
}

impl PolicyLedger {
	pub(crate) fn add(&mut self, sight: Sight<'_>) {
		self.duration = self.duration.saturating_add(sight.duration);
		let subject = Subject::File(sight.path.to_path_buf());
		match sight.outcome {
			SightOutcome::Failed {
				change,
				finding_list,
				is_proven,
			} => {
				self.change_list.extend(change);
				self.failed_list.push(FailedUnit {
					failure: Failure {
						text: finding_text(&finding_list),
						finding_list,
					},
					is_proven,
					subject,
				});
			}
			SightOutcome::Passed => self.passed_list.push(subject),
		}
	}

	pub(crate) fn finish(self) -> PolicyRewrite {
		PolicyRewrite {
			duration: self.duration,
			rewrite: Rewrite {
				change_list: self.change_list,
				judgment: Judgment {
					end: JudgeEnd::Judged,
					note: None,
					passed_list: self.passed_list,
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
