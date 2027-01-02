use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use once::Key;
use setting::{CacheRule, Check, Promise};
use verdict::{Subject, VerdictStore};
use workspace::{View, Workspace};

use crate::answer::{Answer, Trust};
use crate::basis::Basis;
use crate::binary_file::BinaryFile;
use crate::check_survey::CheckSurvey;
use crate::held_file::HeldFile;
use crate::identity::Identity;
use crate::message_unit::{message_key, message_unit};
use crate::own_change::own_change_key;
use crate::promise::promise_text;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::{RecordedMemory, Validity};
use crate::renewal_request::RenewalRequest;
use crate::stored_record::{KeptPromise, Known, StoredRecord};
use crate::survey::Survey;
use crate::unit::{Unit, unit_of, whole_unit_list};
use crate::unit_key::UnitKey;
use crate::unstored::keep_unstored;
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
		now: Timestamp,
	) -> io::Result<bool> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(false);
		};
		if !self.check.recorded {
			return Ok(true);
		}
		let trust = RecordedMemory::read(store, &ready.identity)?.trust_in(
			workspace,
			self.basis.used_place(),
			&Validity {
				limit: ready.age_limit,
				now,
				promise: ready.promise.clone(),
			},
		);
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

	pub fn keep_promise(
		&self,
		store: &VerdictStore,
		outcome: RecordedOutcome,
		now: Timestamp,
		was_traced: bool,
	) -> io::Result<bool> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(false);
		};
		let Some(text) = ready.promise.clone() else {
			return Ok(false);
		};
		let record = StoredRecord {
			known: Known::Promise(KeptPromise { text, was_traced }),
			made: now,
		};
		RecordedMemory::keep(store, &outcome.key(&ready.identity), record).map(|()| true)
	}

	pub fn keep_recorded(&self, run: &RecordedRun<'_>) -> io::Result<RecordEnd> {
		match &self.state {
			PlanState::Ready(ready) if self.check.recorded => run.keep(
				&ready.identity,
				self.basis.used_place(),
				self.check.promise == Promise::Given,
			),
			PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => Ok(
				RecordEnd::LeftOut("the check does not record what it reads".to_owned()),
			),
		}
	}

	pub fn keep_unstored(
		&self,
		store: &VerdictStore,
		cause: &str,
		now: Timestamp,
	) -> io::Result<()> {
		match &self.state {
			PlanState::Ready(ready) => keep_unstored(store, &ready.identity, cause, now),
			PlanState::Blocked(_) | PlanState::Skipped(_) => Ok(()),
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
			if let Some(path) = self.basis.message() {
				return Ok(vec![message_key(path, &unit_key)?]);
			}
			Ok(ready
				.run_list
				.iter()
				.map(|unit| unit_of(survey, &unit_key, &unit.subject).map(|found| found.key))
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
			self.basis.used_place().is_in_cargo_home(path)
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

	#[must_use]
	pub fn remembered_choice(&self) -> Option<&str> {
		self.basis.remembered_choice()
	}

	pub fn renewed(&self, renewal: &RenewalRequest<'_>) -> io::Result<Self> {
		let PlanState::Ready(ready) = &self.state else {
			return Ok(self.clone());
		};
		let renewed = self.surveyed(ready, renewal.view, |survey, identity| {
			let unit_key = UnitKey::new(&identity.key);
			let unit_list: Vec<Unit<'_>> = match self.basis.message() {
				Some(path) => vec![message_unit(path, &unit_key)?],
				None => self.renewed_unit_list(survey, &unit_key, renewal),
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
			let promise = promise_text(
				&self.check,
				&ready.environment,
				&identity.draft.promised_map,
				answer.run_list.first().map(|unit| &unit.key),
			);
			let is_same_tree = *renewal.before == renewal.view.listing.tree;
			ReadyDraft {
				answer,
				changed_source_list: ready.changed_source_list.clone(),
				environment: ready.environment.clone(),
				held_map,
				identity,
				input: None,
				is_forced: false,
				outside: ready.outside.renewed(&outside, is_same_tree),
				promise,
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
	) -> Vec<Unit<'plan>> {
		let is_wanted = |subject: &Subject| {
			renewal.subject_set.contains(subject)
				|| (!self.basis.is_narrowed() && renewal.is_new(subject))
		};
		whole_unit_list(survey, unit_key)
			.into_iter()
			.filter(|unit| is_wanted(&unit.subject()))
			.collect()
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
			let whole_list = whole_unit_list(survey, &UnitKey::new(&ready.identity));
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
