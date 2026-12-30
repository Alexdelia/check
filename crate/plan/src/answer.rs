use std::collections::BTreeSet;
use std::io;
use std::mem;
use std::path::Path;

use jiff::Timestamp;
use once::Key;
use tree::Entry;
use verdict::{CheckMemory, FailedGroup, Recall};

use crate::StoredFailure;
use crate::binary_file::BinaryFile;
use crate::check_survey::CheckSurvey;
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
	pub(crate) fn leave_binary_out(&mut self, survey: &CheckSurvey<'_>, binary: &BinaryFile) {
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
}
