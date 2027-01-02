use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use once::Key;

use crate::{Failure, Remark, Subject, UnitEnd};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Judgment {
	pub end: JudgeEnd,
	pub failed_list: Vec<FailedUnit>,
	pub left_out_map: BTreeMap<Subject, BTreeSet<Key>>,
	pub note: Option<String>,
	pub passed_list: Vec<Subject>,
	pub remark_list: Vec<Remark>,
	pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JudgeEnd {
	Broken(Breakage),
	Judged,
	Stopped,
	TimedOut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Breakage {
	pub help: Option<String>,
	pub message: String,
	pub missing_program: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailedUnit {
	pub failure: Failure,
	pub group: Arc<BTreeSet<Subject>>,
	pub is_proven: bool,
	pub subject: Subject,
}

impl Judgment {
	pub fn add(&mut self, end: UnitEnd) {
		match end {
			UnitEnd::Failed(failed) => self.failed_list.push(failed),
			UnitEnd::Named(_) => {}
			UnitEnd::Passed {
				left_out_set,
				subject,
			} => {
				if !left_out_set.is_empty() {
					drop(self.left_out_map.insert(subject.clone(), left_out_set));
				}
				self.passed_list.push(subject);
			}
		}
	}

	#[must_use]
	pub fn failure_list(&self) -> Vec<Failure> {
		self.failed_list
			.iter()
			.map(|failed| failed.failure.clone())
			.collect()
	}

	#[must_use]
	pub fn passed(&self) -> bool {
		self.end == JudgeEnd::Judged && self.failed_list.is_empty()
	}

	pub fn subject_iter(&self) -> impl Iterator<Item = &Subject> {
		self.failed_list
			.iter()
			.map(|failed| &failed.subject)
			.chain(&self.passed_list)
	}

	#[must_use]
	pub fn without(mut self, subject_set: &BTreeSet<Subject>) -> Self {
		self.failed_list
			.retain(|failed| !subject_set.contains(&failed.subject));
		self.left_out_map
			.retain(|subject, _| !subject_set.contains(subject));
		self.passed_list
			.retain(|subject| !subject_set.contains(subject));
		self
	}

	#[must_use]
	pub const fn without_unit(end: JudgeEnd, text: String) -> Self {
		Self {
			end,
			failed_list: Vec::new(),
			left_out_map: BTreeMap::new(),
			note: None,
			passed_list: Vec::new(),
			remark_list: Vec::new(),
			text,
		}
	}
}
