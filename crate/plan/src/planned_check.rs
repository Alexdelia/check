use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use once::Key;
use policy::FileState;
use setting::{CacheRule, Check};
use verdict::{Subject, VerdictStore};
use workspace::{View, Workspace};

use crate::answer::{Answer, Trust};
use crate::basis::{Basis, JudgedMessage};
use crate::binary_file::BinaryFile;
use crate::check_survey::CheckSurvey;
use crate::file_state::state_map_of;
use crate::held_file::HeldFile;
use crate::identity::Identity;
use crate::message_unit::message_unit;
use crate::own_change::own_change_key;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::RecordedMemory;
use crate::renewal_request::RenewalRequest;
use crate::survey::Survey;
use crate::unit::{Unit, unit_of, whole_unit_list};
use crate::unit_key::UnitKey;
use crate::watched_folder::watched_folder_set;
use crate::{OutwardDifference, PlanState, ReadyCheck, RecordEnd, RecordedOutcome, RecordedRun};

#[derive(Clone, Debug)]
pub struct PlannedCheck {
	pub basis: Basis,
	pub check: Check,
	pub state: PlanState,
}

impl PlannedCheck {
	pub fn holds_record(
		&self,
		store: &VerdictStore,
		workspace: &Workspace,
		outcome: RecordedOutcome,
	) -> io::Result<bool> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(false);
		};
		if !self.check.recorded {
			return Ok(true);
		}
		let trust = RecordedMemory::read(store, &ready.identity)?
			.trust_in(workspace, self.basis.unrecorded());
		Ok(match outcome {
			RecordedOutcome::Failed => trust.failure,
			RecordedOutcome::Passed => trust.pass,
		})
	}

	#[must_use]
	pub fn identity(&self) -> Option<Key> {
		match &self.state {
			PlanState::Ready(ready) => Some(ready.identity),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		}
	}

	pub fn keep_recorded(&self, run: &RecordedRun<'_>) -> io::Result<RecordEnd> {
		match &self.state {
			PlanState::Ready(ready) if self.check.recorded => {
				run.keep(&ready.identity, self.basis.unrecorded())
			}
			PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => Ok(
				RecordEnd::LeftOut("the check does not record what it reads".to_owned()),
			),
		}
	}

	pub fn key_list(&self, view: &View<'_>) -> io::Result<Vec<Option<Key>>> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(Vec::new());
		};
		if ready.run_list.is_empty() {
			return Ok(Vec::new());
		}
		self.surveyed(ready, view, |survey, identity| {
			let unit_key = UnitKey::new(&identity.key);
			if let Some(message) = self.basis.message() {
				return Ok(vec![message_key(message, &unit_key)?]);
			}
			let path_list = ready.run_list.iter().filter_map(|unit| unit.subject.path());
			let state_map = state_map_of(survey, &self.basis, path_list)?;
			let plain = FileState::default();
			let state_of = |subject: &Subject| {
				let known = subject.path().and_then(|path| state_map.get(path));
				known.unwrap_or(&plain)
			};
			Ok(ready
				.run_list
				.iter()
				.map(|unit| {
					unit_of(survey, &unit_key, &unit.subject, state_of(&unit.subject))
						.map(|found| found.key)
				})
				.collect())
		})
	}

	#[must_use]
	pub fn leaves_out(&self, path: &Path) -> bool {
		self.basis.exclude().excludes(path)
			|| self
				.check
				.exclude_list
				.iter()
				.any(|exclude| exclude.excludes(path))
	}

	pub fn outward_difference(
		&self,
		worktree: &Path,
		place: &Path,
	) -> io::Result<Option<OutwardDifference>> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(None);
		};
		ready.outward.difference(worktree, place, &|path| {
			self.basis.unrecorded().is_in_cargo_home(path)
		})
	}

	#[must_use]
	pub fn own_change_key(&self) -> Option<Key> {
		match &self.state {
			PlanState::Ready(ready) => Some(own_change_key(&ready.work, &self.check)),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		}
	}

	#[must_use]
	pub const fn own_change_set(&self) -> &BTreeSet<PathBuf> {
		self.basis.own_change_set()
	}

	pub fn renewed(&self, renewal: &RenewalRequest<'_>) -> io::Result<Self> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(self.clone());
		};
		let renewed = self.surveyed(ready, renewal.view, |survey, identity| {
			let unit_key = UnitKey::new(&identity.key);
			let unit_list: Vec<Unit<'_>> = match self.basis.message() {
				Some(message) => vec![message_unit(message, &unit_key)?],
				None => self.renewed_unit_list(survey, &unit_key, renewal)?,
			};
			let (known_list, open_list): (Vec<_>, Vec<_>) = unit_list
				.into_iter()
				.partition(|unit| renewal.trusts(&unit.key));
			let memory = renewal
				.store
				.filter(|_| !self.check.recorded && self.check.cache != CacheRule::Never)
				.map(|store| store.memory(&identity.key, ready.age_limit))
				.transpose()?;
			let mut answer = Answer::of(known_list, memory.as_ref(), renewal.now, Trust::FULL)?;
			answer.run_list.extend(open_list);
			let held_map =
				answer.leave_binary_out(survey, &BinaryFile::default(), &HeldFile::default())?;
			let outside = survey.outside().with(&identity.draft.outside);
			let is_same_tree = *renewal.before == renewal.view.listing.tree;
			ReadyDraft {
				answer,
				basis: &self.basis,
				environment: ready.environment.clone(),
				held_map,
				identity,
				is_forced: false,
				outside: ready.outside.renewed(&outside, is_same_tree),
				store: None,
				survey,
				work: ready.work,
			}
			.ready()
		})?;
		Ok(Self {
			state: PlanState::Ready(Box::new(renewed)),
			..self.clone()
		})
	}

	fn renewed_unit_list<'plan>(
		&self,
		survey: &CheckSurvey<'plan>,
		unit_key: &UnitKey,
		renewal: &RenewalRequest<'_>,
	) -> io::Result<Vec<Unit<'plan>>> {
		let is_wanted = |subject: &Subject| {
			renewal.subject_set.contains(subject)
				|| (!self.basis.is_narrowed() && renewal.is_new(subject))
		};
		Ok(whole_unit_list(survey, &self.basis, unit_key)?
			.into_iter()
			.filter(|unit| is_wanted(&unit.subject()))
			.collect())
	}

	pub fn subject_set(&self, view: &View<'_>) -> io::Result<BTreeSet<Subject>> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(BTreeSet::new());
		};
		let known_list = ready
			.run_list
			.iter()
			.map(|unit| &unit.subject)
			.chain(ready.failed_list.iter().map(|failed| &failed.subject));
		let mut subject_set: BTreeSet<Subject> = known_list.cloned().collect();
		if ready.passed_list.is_empty() {
			return Ok(subject_set);
		}
		let passed_set: BTreeSet<Key> = ready.passed_list.iter().copied().collect();
		self.surveyed(ready, view, |survey, _| {
			let whole_list = whole_unit_list(survey, &self.basis, &UnitKey::new(&ready.identity))?;
			let passed_list: Vec<&Unit<'_>> = whole_list
				.iter()
				.filter(|unit| passed_set.contains(&unit.key))
				.collect();
			if passed_list.len() < passed_set.len() {
				subject_set.extend(whole_list.iter().map(Unit::subject));
			} else {
				subject_set.extend(passed_list.into_iter().map(Unit::subject));
			}
			Ok(())
		})?;
		Ok(subject_set)
	}

	fn surveyed<Output>(
		&self,
		ready: &ReadyCheck,
		view: &View<'_>,
		act: impl FnOnce(&CheckSurvey<'_>, &Identity<'_>) -> io::Result<Output>,
	) -> io::Result<Output> {
		let survey = Survey::new(*view, self.basis.exclude());
		let check_survey = CheckSurvey::new(&self.check, &survey)?;
		let identity = Identity::of(&check_survey, &ready.environment.part_map, &self.basis)?;
		act(&check_survey, &identity)
	}

	pub fn watched_folder_set(&self, view: &View<'_>) -> io::Result<BTreeSet<PathBuf>> {
		if self.basis.message().is_some() {
			return Ok(BTreeSet::new());
		}
		let survey = Survey::new(*view, self.basis.exclude());
		CheckSurvey::new(&self.check, &survey).map(|known| watched_folder_set(&known))
	}
}

fn message_key(message: &JudgedMessage, unit_key: &UnitKey) -> io::Result<Option<Key>> {
	match fs::read(&message.path) {
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		read => read.map(|content| Some(unit_key.message(&content, &message.state))),
	}
}
