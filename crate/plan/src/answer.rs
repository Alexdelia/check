use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::mem;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use once::Key;
use setting::Kind;
use tree::{ByteRule, Entry};
use verdict::{CheckMemory, FailedGroup, Recall, Subject};

use crate::StoredFailure;
use crate::binary_file::BinaryFile;
use crate::check_survey::CheckSurvey;
use crate::held_file::HeldFile;
use crate::unit::{Unit, UnitPlace};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Trust {
	pub failure: bool,
	pub pass: bool,
}

impl Trust {
	pub(crate) const FULL: Self = Self {
		failure: true,
		pass: true,
	};
}

#[derive(Debug, Default)]
pub(crate) struct Answer<'plan> {
	pub binary_list: Vec<Unit<'plan>>,
	pub failed_list: Vec<StoredFailure>,
	pub is_expired: bool,
	pub is_outdated: bool,
	pub passed_list: Vec<Key>,
	pub run_list: Vec<Unit<'plan>>,
}

impl<'plan> Answer<'plan> {
	pub(crate) const fn is_empty(&self) -> bool {
		self.failed_list.is_empty() && self.passed_list.is_empty() && self.run_list.is_empty()
	}

	pub(crate) fn leave_binary_out(
		&mut self,
		survey: &CheckSurvey<'_>,
		binary: &BinaryFile,
		held: &HeldFile,
	) -> io::Result<BTreeMap<PathBuf, ByteRule>> {
		let mut held_map = held.rule_map(survey, self.unpassed_list())?;
		let encoded_list: Vec<Unit<'plan>> = self
			.run_list
			.extract_if(.., |unit| {
				unit.subject()
					.path()
					.is_some_and(|path| held_map.get(path) == Some(&ByteRule::Encoded))
			})
			.collect();
		self.pass_binary_content(survey, binary);
		self.run_list.extend(encoded_list);
		if matches!(&survey.check.kind, Kind::Policy(policy) if policy.repairs()) {
			let unjudged_map: BTreeMap<PathBuf, ByteRule> = held_map
				.extract_if(.., |_, rule| *rule != ByteRule::Exact)
				.collect();
			let is_judged = |subject: &Subject| {
				subject
					.path()
					.is_none_or(|path| !unjudged_map.contains_key(path))
			};
			self.failed_list.retain(|failed| is_judged(&failed.subject));
			self.run_list.retain(|unit| is_judged(&unit.subject()));
		}
		Ok(held_map)
	}

	pub(crate) fn of(
		unit_list: Vec<Unit<'plan>>,
		memory: Option<&CheckMemory>,
		now: Timestamp,
		trust: Trust,
	) -> io::Result<Self> {
		let mut answer = Self::default();
		let Some(known) = memory else {
			answer.run_list = unit_list;
			return Ok(answer);
		};
		let unit_set: BTreeSet<Key> = unit_list.iter().map(|unit| unit.key).collect();
		let mut group = FailedGroup::new(known, unit_set, now);
		for unit in unit_list {
			match known.recall(&unit.key, now)? {
				Recall::Expired => {
					answer.is_expired = true;
					answer.run_list.push(unit);
				}
				Recall::Failed(_) if !trust.failure => {
					answer.is_outdated = true;
					answer.run_list.push(unit);
				}
				Recall::Failed(failure) if !group.is_current(&failure)? => {
					answer.run_list.push(unit);
				}
				Recall::Failed(failure) => answer.failed_list.push(StoredFailure {
					failure,
					key: unit.key,
					subject: unit.subject(),
				}),
				Recall::Passed if !trust.pass => {
					answer.is_outdated = true;
					answer.run_list.push(unit);
				}
				Recall::Passed => answer.passed_list.push(unit.key),
				Recall::Unknown => answer.run_list.push(unit),
			}
		}
		Ok(answer)
	}

	pub(crate) fn pass_all(&mut self) {
		self.passed_list
			.extend(mem::take(&mut self.run_list).iter().map(|unit| unit.key));
	}

	fn pass_binary_content(&mut self, survey: &CheckSurvey<'_>, binary: &BinaryFile) {
		if !survey.check.file.text {
			return;
		}
		let file_list: Vec<(&Path, &Entry)> = self
			.run_list
			.iter()
			.filter_map(|unit| match unit.place {
				UnitPlace::File(position, path) => Some((path, survey.file(position)?.entry)),
				UnitPlace::Folder(_) | UnitPlace::Message(_) | UnitPlace::Project => None,
			})
			.collect();
		if file_list.len() != self.run_list.len() {
			return;
		}
		let flag_list = binary.flag_list(survey.survey, &file_list);
		for (unit, is_binary) in mem::take(&mut self.run_list).into_iter().zip(flag_list) {
			if is_binary {
				self.passed_list.push(unit.key);
				self.binary_list.push(unit);
			} else {
				self.run_list.push(unit);
			}
		}
	}

	fn unpassed_list(&self) -> Vec<PathBuf> {
		let stored_list = self.failed_list.iter().map(|failed| failed.subject.clone());
		stored_list
			.chain(self.run_list.iter().map(Unit::subject))
			.filter_map(|subject| subject.path().map(Path::to_path_buf))
			.collect()
	}
}
