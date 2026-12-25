use std::collections::{BTreeMap, BTreeSet};

use verdict::{FailedUnit, JudgeProgress, Subject};

use crate::finding_rule::FindingRule;
use crate::unit_failure::UnitFailure;

#[derive(Debug)]
pub(crate) struct Tally {
	decided: usize,
	failure_map: BTreeMap<Subject, UnitFailure>,
	pass_map: BTreeMap<Subject, usize>,
	total: usize,
	variant_count: usize,
}

impl Tally {
	pub(crate) fn fail(&mut self, subject: Subject, failure: UnitFailure) {
		self.decided = self.decided.saturating_add(1);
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
			failure_map: BTreeMap::new(),
			pass_map: BTreeMap::new(),
			total: subject_set.len(),
			variant_count,
		}
	}

	pub(crate) fn pass(&mut self, subject: Subject) {
		self.decided = self.decided.saturating_add(1);
		let count = self.pass_map.entry(subject).or_default();
		*count = count.saturating_add(1);
	}

	pub(crate) fn progress(&self) -> JudgeProgress {
		let failed = self.failure_map.len();
		let done = self
			.decided
			.checked_div(self.variant_count)
			.unwrap_or_default();
		JudgeProgress {
			done: wide(done.max(failed)),
			failed: wide(failed),
			total: wide(self.total),
		}
	}
}

pub(crate) fn wide(count: usize) -> u64 {
	u64::try_from(count).unwrap_or(u64::MAX)
}
