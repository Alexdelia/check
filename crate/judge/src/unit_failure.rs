use std::collections::HashSet;
use std::path::Path;

use finding::{Finding, Severity};
use verdict::{FailedUnit, Failure, Subject};

use crate::answer::Answer;
use crate::finding_rule::FindingRule;

const DETAIL_LINE_COUNT: usize = 6;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct UnitFailure {
	pub code: i32,
	pub finding_list: Vec<Finding>,
	pub text: String,
}

impl UnitFailure {
	pub(crate) fn join(&mut self, other: Self) {
		self.finding_list.extend(other.finding_list);
		if self.text.is_empty() {
			self.text = other.text;
		} else if !other.text.is_empty() && other.text != self.text {
			self.text.push('\n');
			self.text.push_str(&other.text);
		}
	}

	pub(crate) fn of(answer: &Answer) -> Self {
		Self {
			code: answer.code,
			finding_list: answer.finding_list.clone(),
			text: answer.text.clone(),
		}
	}

	pub(crate) fn unit(self, subject: Subject, rule: FindingRule) -> FailedUnit {
		let mut seen_set = HashSet::new();
		let unique_list: Vec<Finding> = self
			.finding_list
			.into_iter()
			.filter(|finding| seen_set.insert(finding.clone()))
			.collect();
		let is_proven = unique_list.iter().any(|finding| rule.proves(finding));
		let mut finding_list = ranked(unique_list, rule);
		if finding_list.is_empty() {
			finding_list.push(unexplained(&self.text, self.code));
		}
		if let Some(path) = subject.path().filter(|path| !path.as_os_str().is_empty()) {
			finding_list = finding_list
				.into_iter()
				.map(|finding| placed(finding, path))
				.collect();
		}
		FailedUnit {
			failure: Failure {
				finding_list,
				text: self.text,
			},
			is_proven,
			subject,
		}
	}
}

fn placed(finding: Finding, path: &Path) -> Finding {
	if finding.path.is_some() {
		finding
	} else {
		finding.at(path)
	}
}

fn ranked(finding_list: Vec<Finding>, rule: FindingRule) -> Vec<Finding> {
	let (failing_list, other_list): (Vec<Finding>, Vec<Finding>) = finding_list
		.into_iter()
		.partition(|finding| rule.fails(finding));
	let (warning_list, info_list): (Vec<Finding>, Vec<Finding>) = other_list
		.into_iter()
		.partition(|finding| finding.severity == Severity::Warning);
	let shown_info_list = if failing_list.is_empty() {
		info_list
	} else {
		Vec::new()
	};
	[failing_list, warning_list, shown_info_list].concat()
}

pub(crate) fn unexplained(text: &str, code: i32) -> Finding {
	let line_list: Vec<&str> = text
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty())
		.collect();
	let Some(last) = line_list.last() else {
		return Finding::error(format!("exit code {code}"));
	};
	let finding = Finding::error(last.trim_start());
	if line_list.len() == 1 {
		return finding;
	}
	let start = line_list.len().saturating_sub(DETAIL_LINE_COUNT);
	finding.detailed(line_list.get(start..).unwrap_or_default().join("\n"))
}
