use std::collections::{BTreeMap, BTreeSet};

use verdict::{FailedUnit, JudgeProgress, Subject, UnitEnd};

use crate::excluded_finding::ExcludedTally;
use crate::finding_rule::FindingRule;
use crate::unit_failure::UnitFailure;

#[derive(Debug)]
pub(crate) struct Tally {
	decided: usize,
	decided_map: BTreeMap<Subject, usize>,
	failure_map: BTreeMap<Subject, UnitFailure>,
	pass_map: BTreeMap<Subject, usize>,
	total: usize,
	variant_count: usize,
}

impl Tally {
	fn decide(&mut self, subject: &Subject) {
		self.decided = self.decided.saturating_add(1);
		let count = self.decided_map.entry(subject.clone()).or_default();
		*count = count.saturating_add(1);
	}

	pub(crate) fn fail(&mut self, subject: Subject, failure: UnitFailure) {
		self.decide(&subject);
		self.failure_map.entry(subject).or_default().join(failure);
	}

	pub(crate) fn finish(self, rule: FindingRule) -> (Vec<FailedUnit>, Vec<Subject>) {
		let passed_list = self
			.pass_map
			.into_iter()
			.filter(|(subject, count)| {
				*count == self.variant_count && !self.failure_map.contains_key(subject)
			})
			.map(|(subject, _)| subject)
			.collect();
		let failed_list = self
			.failure_map
			.into_iter()
			.map(|(subject, failure)| failure.unit(subject, rule))
			.collect();
		(failed_list, passed_list)
	}

	pub(crate) fn new(subject_set: &BTreeSet<Subject>, variant_count: usize) -> Self {
		Self {
			decided: 0,
			decided_map: BTreeMap::new(),
			failure_map: BTreeMap::new(),
			pass_map: BTreeMap::new(),
			total: subject_set.len(),
			variant_count,
		}
	}

	pub(crate) fn pass(&mut self, subject: Subject) {
		self.decide(&subject);
		let count = self.pass_map.entry(subject).or_default();
		*count = count.saturating_add(1);
	}

	pub(crate) fn progress(&self) -> JudgeProgress {
		let failed = self.failure_map.len();
		let done = self
			.decided
			.checked_div(self.variant_count)
			.unwrap_or_default();
		let ended = wide(done.max(failed));
		JudgeProgress {
			done: ended,
			failed: wide(failed),
			kept: ended,
			total: wide(self.total),
		}
	}

	pub(crate) fn settled(
		&self,
		subject: &Subject,
		rule: FindingRule,
		left_out: &ExcludedTally,
	) -> Option<UnitEnd> {
		if self.decided_map.get(subject) != Some(&self.variant_count) {
			return None;
		}
		Some(self.failure_map.get(subject).map_or_else(
			|| UnitEnd::Passed {
				left_out_set: left_out.of(subject),
				subject: subject.clone(),
			},
			|failure| UnitEnd::Failed(failure.clone().unit(subject.clone(), rule)),
		))
	}
}

pub(crate) fn wide(count: usize) -> u64 {
	u64::try_from(count).unwrap_or(u64::MAX)
}
