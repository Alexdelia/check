use std::collections::{BTreeSet, HashSet};
use std::mem;
use std::sync::Arc;

use finding::{Finding, Guess, LeftOut, Severity, bare_message};
use verdict::{FailedUnit, Failure, Subject};

use crate::answer::Answer;
use crate::finding_rule::{FindingRule, strongest};
use crate::unfailed_report::unfailed_report;

const DETAIL_LINE_COUNT: usize = 6;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct UnitFailure {
	pub code: i32,
	pub finding_list: Vec<Finding>,
	pub group: Arc<BTreeSet<Subject>>,
	pub guess: Guess,
	pub is_told_beside: bool,
	pub text: String,
}

impl UnitFailure {
	const fn is_explained(&self) -> bool {
		let is_guessed = self.guess.is_whole && !self.guess.finding_list.is_empty();
		is_guessed || self.is_told_beside || !self.finding_list.is_empty() || self.text.is_empty()
	}

	pub(crate) fn join(&mut self, other: Self) {
		if *self == Self::default() {
			*self = other;
			return;
		}
		let is_whole = self.is_explained() && other.is_explained();
		if self.code == 0_i32 {
			self.code = other.code;
		}
		self.group = joined(&self.group, other.group);
		self.finding_list.extend(other.finding_list);
		self.guess = Guess {
			finding_list: [
				mem::take(&mut self.guess.finding_list),
				other.guess.finding_list,
			]
			.concat(),
			is_whole,
			left_out: self.guess.left_out.with(other.guess.left_out),
		};
		self.is_told_beside &= other.is_told_beside;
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
			guess: Guess::clone(&answer.guess),
			is_told_beside: false,
			text: answer.text.clone(),
		}
	}

	pub(crate) fn unit(self, subject: Subject, rule: FindingRule) -> FailedUnit {
		let blamed_list = blamed(unique(self.finding_list), rule);
		let is_proven = blamed_list.iter().any(|finding| rule.proves(finding));
		let mut finding_list = ranked(blamed_list, rule);
		let is_guessed = finding_list.is_empty() && !self.guess.finding_list.is_empty();
		if is_guessed {
			finding_list = blamed_guess(unique(self.guess.finding_list), rule);
		}
		let is_unexplained = if is_guessed {
			!self.guess.is_whole
		} else {
			finding_list.is_empty() && !self.is_told_beside
		};
		if is_unexplained {
			let finding = if rule.reads_tap {
				unfailed_report(&self.text, self.code)
			} else {
				unexplained(&self.text, self.code, &finding_list)
			};
			finding_list.push(match subject.path() {
				Some(path) if !path.as_os_str().is_empty() => finding.at(path),
				_ => finding,
			});
		}
		FailedUnit {
			failure: Failure {
				finding_list: if rule.reads_tap {
					named(finding_list, &subject)
				} else {
					finding_list
				},
				left_out: if is_guessed {
					self.guess.left_out
				} else {
					LeftOut::default()
				},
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

fn blamed_guess(finding_list: Vec<Finding>, rule: FindingRule) -> Vec<Finding> {
	let (told_list, blamable_list): (Vec<Finding>, Vec<Finding>) = finding_list
		.into_iter()
		.partition(|finding| finding.severity == Severity::Info);
	blamed(blamable_list, rule)
		.into_iter()
		.chain(told_list)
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

fn named(finding_list: Vec<Finding>, subject: &Subject) -> Vec<Finding> {
	let Subject::File(file) = subject else {
		return finding_list;
	};
	finding_list
		.into_iter()
		.map(|finding| match finding.path {
			None if finding.line.is_none() => finding.at(file),
			_ => finding,
		})
		.collect()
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

pub(crate) fn unexplained(text: &str, code: i32, told_list: &[Finding]) -> Finding {
	let line_list: Vec<&str> = text
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty())
		.collect();
	let is_told = |line: &str| {
		told_list
			.iter()
			.any(|finding| !finding.message.is_empty() && line.contains(&finding.message))
	};
	let is_error = |line: &&&str| bare_message(line) != line.trim() && !is_told(line);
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

fn unique(finding_list: Vec<Finding>) -> Vec<Finding> {
	let mut seen_set = HashSet::new();
	finding_list
		.into_iter()
		.filter(|finding| seen_set.insert(finding.clone()))
		.collect()
}
