use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use environment::CheckEnvironment;
use once::Key;
use tree::ByteRule;
use verdict::{RunRecord, Subject, VerdictStore};

use crate::age_limit::age_limit;
use crate::answer::Answer;
use crate::check_survey::CheckSurvey;
use crate::entry_text::entry_text;
use crate::identity::Identity;
use crate::outside_memory::OutsideMemory;
use crate::path_text::path_text;
use crate::unit::{Unit, UnitPlace};
use crate::unread_store::UnreadStore;
use crate::unstored::unstored;
use crate::why::Why;
use crate::{PlannedUnit, ReadyCheck, Reason};

#[derive(Debug)]
pub(crate) struct ReadyDraft<'plan> {
	pub answer: Answer<'plan>,
	pub changed_source_list: Vec<PathBuf>,
	pub environment: CheckEnvironment,
	pub held_map: BTreeMap<PathBuf, ByteRule>,
	pub identity: &'plan Identity<'plan>,
	pub input: Option<Reason>,
	pub is_forced: bool,
	pub outside: OutsideMemory,
	pub promise: Option<String>,
	pub store: Option<&'plan VerdictStore>,
	pub survey: &'plan CheckSurvey<'plan>,
	pub work: Key,
}

impl ReadyDraft<'_> {
	fn binary_list(&self) -> Vec<Key> {
		self.answer
			.binary_list
			.iter()
			.map(|unit| unit.key)
			.collect()
	}

	fn failed_path_list(&self) -> impl Iterator<Item = &Path> {
		self.answer
			.failed_list
			.iter()
			.filter_map(|failed| failed.subject.path())
	}

	fn ignored_set(&self) -> BTreeSet<PathBuf> {
		self.survey
			.literal_map
			.keys()
			.chain(&self.identity.draft.ignored_set)
			.cloned()
			.collect()
	}

	fn input_map(&self) -> BTreeMap<String, String> {
		let survey = self.survey;
		if survey.is_file_unit() || self.answer.run_list.is_empty() {
			return BTreeMap::new();
		}
		let untracked_set = &survey.survey.view.listing.untracked_set;
		let tells_untracked = survey.tracks_nothing_unseen();
		let listed = survey.position_list.iter().filter_map(|position| {
			let file = survey.file(*position)?;
			let text = survey
				.link
				.text(*position)
				.map_or_else(|| entry_text(file.entry), ToOwned::to_owned);
			let is_untracked = tells_untracked && untracked_set.contains(file.path);
			Some((
				path_text(file.path),
				if is_untracked {
					format!("untracked {text}")
				} else {
					text
				},
			))
		});
		listed
			.chain(
				survey
					.literal_map
					.iter()
					.map(|(path, text)| (path_text(path), text.clone())),
			)
			.collect()
	}

	fn input_set(&self) -> BTreeSet<PathBuf> {
		if self.answer.run_list.is_empty() && self.answer.failed_list.is_empty() {
			return BTreeSet::new();
		}
		let mut input_set = self.identity.draft.path_set.clone();
		if self.survey.is_file_unit() {
			input_set.extend(self.answer.run_list.iter().filter_map(file_path));
			input_set.extend(
				self.failed_path_list()
					.filter(|path| self.survey.survey.position(path).is_some())
					.map(Path::to_path_buf),
			);
			return input_set;
		}
		for position in &self.survey.position_list {
			if let Some(file) = self.survey.file(*position)
				&& self.is_read(file.path)
			{
				let _: bool = input_set.insert(file.path.to_path_buf());
				input_set.extend(self.survey.link.path_list(*position).iter().cloned());
			}
		}
		input_set
	}

	fn is_read(&self, path: &Path) -> bool {
		let is_read_by_run = self.answer.run_list.iter().any(|unit| match unit.place {
			UnitPlace::File(..) | UnitPlace::Message(_) => false,
			UnitPlace::Folder(folder) => self.survey.folder_reads(folder, path),
			UnitPlace::Project => true,
		});
		is_read_by_run
			|| self
				.answer
				.failed_list
				.iter()
				.any(|failed| match &failed.subject {
					Subject::Directory(folder) => self.survey.folder_reads(folder, path),
					Subject::File(_) => false,
					Subject::Project => true,
				})
	}

	fn last_run(&self, run_list: &[PlannedUnit]) -> io::Result<Option<RunRecord>> {
		self.store
			.filter(|_| !run_list.is_empty())
			.map(|store| {
				store
					.last_run(&self.work)
					.map_err(|error| UnreadStore::error(store, error))
			})
			.transpose()
			.map(Option::flatten)
	}

	pub(crate) fn ready(self) -> io::Result<ReadyCheck> {
		let input_set = self.input_set();
		let record = RunRecord {
			input_map: self.input_map(),
			part_map: self.identity.draft.part_map.clone(),
			passed: false,
		};
		let run_list: Vec<PlannedUnit> = self.answer.run_list.iter().map(Unit::planned).collect();
		let last = self.last_run(&run_list)?;
		let unstored = self.unstored(&run_list)?;
		let reason = Why {
			input: self.input.as_ref(),
			is_expired: self.answer.is_expired,
			is_forced: self.is_forced,
			last: last.as_ref(),
			record: &record,
			run_list: &run_list,
			unstored: unstored.as_deref(),
		}
		.reason();
		let ignored_set = self.ignored_set();
		let unkeyed = self.unkeyed();
		let binary_list = self.binary_list();
		Ok(ReadyCheck {
			age_limit: age_limit(self.survey.check.cache),
			binary_list,
			changed_source_list: self.changed_source_list,
			environment: self.environment,
			failed_list: self.answer.failed_list,
			held_map: self.held_map,
			identity: self.identity.key,
			ignored_list: ignored_set.iter().cloned().collect(),
			input_set,
			outside: self.outside,
			outward: self.identity.draft.outward.clone(),
			passed_list: self.answer.passed_list,
			promise: self.promise,
			reads_history: self.identity.draft.reads_history,
			reason,
			record,
			run_list,
			shared_set: ignored_set
				.union(&self.identity.draft.path_set)
				.cloned()
				.collect(),
			unkeyed,
			work: self.work,
		})
	}

	fn unkeyed(&self) -> Option<PathBuf> {
		self.identity.draft.unkeyed.clone().or_else(|| {
			self.survey
				.position_list
				.iter()
				.filter(|_| !self.survey.check.recorded)
				.find_map(|position| self.survey.link.unkeyed(*position))
		})
	}

	fn unstored(&self, run_list: &[PlannedUnit]) -> io::Result<Option<String>> {
		self.store
			.filter(|_| !run_list.is_empty() && self.input.is_none())
			.map(|store| {
				unstored(store, &self.identity.key)
					.map_err(|error| UnreadStore::error(store, error))
			})
			.transpose()
			.map(Option::flatten)
	}
}

fn file_path(unit: &Unit<'_>) -> Option<PathBuf> {
	match unit.place {
		UnitPlace::File(_, path) => Some(path.to_path_buf()),
		UnitPlace::Folder(_) | UnitPlace::Message(_) | UnitPlace::Project => None,
	}
}
