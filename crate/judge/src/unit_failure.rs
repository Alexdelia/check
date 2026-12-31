use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use finding::{Finding, Severity, bare_message};
use verdict::{FailedUnit, Failure, Subject};

use crate::answer::Answer;
use crate::finding_rule::{FindingRule, strongest};

const DETAIL_LINE_COUNT: usize = 6;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct UnitFailure {
	pub code: i32,
	pub finding_list: Vec<Finding>,
	pub group: Arc<BTreeSet<Subject>>,
	pub text: String,
}

impl UnitFailure {
	pub(crate) fn join(&mut self, other: Self) {
		if self.code == 0_i32 {
			self.code = other.code;
		}
		self.group = joined(&self.group, other.group);
		self.finding_list.extend(other.finding_list);
		if other.text.is_empty() || other.text == self.text {
			return;
		}
		if !self.text.is_empty() {
			self.text.push('\n');
		}
		self.text.push_str(&other.text);
	}

	pub(crate) fn of(answer: &Answer) -> Self {
		Self {
			code: answer.code,
			finding_list: answer.finding_list.clone(),
			group: Arc::default(),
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
		let blamed_list = blamed(unique_list, rule);
		let is_proven = blamed_list.iter().any(|finding| rule.proves(finding));
		let mut finding_list = ranked(blamed_list, rule);
		if finding_list.is_empty() {
			let finding = unexplained(&self.text, self.code);
			finding_list.push(match subject.path() {
				Some(path) if !path.as_os_str().is_empty() => finding.at(path),
				_ => finding,
			});
		}
		FailedUnit {
			failure: Failure {
				finding_list,
				text: self.text,
				..Failure::default()
			},
			group: self.group,
			is_proven,
			subject,
		}
	}
}

fn blamed(finding_list: Vec<Finding>, rule: FindingRule) -> Vec<Finding> {
	let highest = strongest(&finding_list);
	let fails_by_exit = !finding_list.iter().any(|finding| rule.fails(finding));
	finding_list
		.into_iter()
		.map(|finding| Finding {
			severity: if rule.fails(&finding)
				|| (fails_by_exit && Some(finding.severity) == highest)
			{
				Severity::Error
			} else {
				finding.severity
			},
			..finding
		})
		.collect()
}

fn joined(known: &Arc<BTreeSet<Subject>>, next: Arc<BTreeSet<Subject>>) -> Arc<BTreeSet<Subject>> {
	if next.is_empty() {
		Arc::clone(known)
	} else if known.is_empty() {
		next
	} else {
		Arc::new(known.union(&next).cloned().collect())
	}
}

fn ranked(finding_list: Vec<Finding>, rule: FindingRule) -> Vec<Finding> {
	let (failing_list, other_list): (Vec<Finding>, Vec<Finding>) = finding_list
		.into_iter()
		.partition(|finding| rule.fails(finding));
	failing_list
		.into_iter()
		.chain(
			other_list
				.into_iter()
				.filter(|finding| finding.severity == Severity::Warning),
		)
		.collect()
}

pub(crate) fn unexplained(text: &str, code: i32) -> Finding {
	let line_list: Vec<&str> = text
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty())
		.collect();
	let is_error = |line: &&&str| bare_message(line) != line.trim();
	let Some(head) = line_list.iter().find(is_error).or_else(|| line_list.last()) else {
		return Finding::error(format!("exit code {code}"));
	};
	let finding = Finding::error(bare_message(head));
	let rest_list: Vec<&str> = line_list
		.iter()
		.filter(|line| *line != head)
		.copied()
		.collect();
	if rest_list.is_empty() {
		return finding;
	}
	let start = rest_list.len().saturating_sub(DETAIL_LINE_COUNT);
	finding.detailed(rest_list.get(start..).unwrap_or_default().join("\n"))
}
