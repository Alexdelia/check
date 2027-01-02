use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::PathBuf;

use once::{Key, KeyEncoder};
use plan::{PlanState, PlannedCheck};
use setting::UnitRule;
use verdict::{LastEnd, LastOutcome, LastRun, Told};
use workspace::Target;

use crate::check_end::{CheckEnd, Origin, Verdict};
use crate::opened::Opened;

const FAILURE_DOMAIN: &str = "told failure";
const FAILURE_VERSION: u32 = 1;

#[derive(Debug, Default)]
pub(crate) struct WorktreeMemory {
	failed_map: RefCell<BTreeMap<String, FailedPart>>,
	folder: Option<PathBuf>,
	told: Option<Told>,
	written_map: RefCell<BTreeMap<String, BTreeSet<PathBuf>>>,
}

#[derive(Debug, Default)]
struct FailedPart {
	key_set: BTreeSet<Key>,
	name_list: Vec<String>,
}

impl WorktreeMemory {
	fn failed_key_set(&self, planned: &PlannedCheck, end: &CheckEnd) -> BTreeSet<Key> {
		let name = &planned.check.name;
		let mut key_set = self
			.failed_map
			.borrow()
			.get(name)
			.map_or_else(BTreeSet::new, |part| part.key_set.clone());
		if let PlanState::Ready(ready) = &planned.state {
			key_set.extend(ready.failed_list.iter().map(|stored| stored.key));
		}
		if key_set.is_empty() || matches!(end.verdict, Verdict::Broken(_)) {
			let _: bool = key_set.insert(whole_key(planned, end));
		}
		key_set
	}

	pub(crate) fn failed_unit(&self, check: &str, key: Key, unit: String) -> bool {
		let mut failed_map = self.failed_map.borrow_mut();
		let part = failed_map.entry(check.to_owned()).or_default();
		if part.key_set.insert(key) {
			part.name_list.push(unit);
		}
		self.is_new(check, &key)
	}

	fn is_new(&self, check: &str, key: &Key) -> bool {
		self.told
			.as_ref()
			.is_none_or(|told| told.is_new(check, key))
	}

	pub(crate) fn is_new_failure(&self, planned: &PlannedCheck, end: &CheckEnd) -> bool {
		self.failed_key_set(planned, end)
			.iter()
			.any(|key| self.is_new(&planned.check.name, key))
	}

	pub(crate) fn keep_last(&self, name: &str, end: &CheckEnd) -> io::Result<()> {
		let Some((folder, outcome)) = self.folder.as_ref().zip(last_outcome(end)) else {
			return Ok(());
		};
		LastRun::keep(
			folder,
			name,
			LastEnd {
				failed_list: self
					.failed_map
					.borrow()
					.get(name)
					.map_or_else(Vec::new, |part| part.name_list.clone()),
				outcome,
				took_ms: u64::try_from(end.duration.as_millis()).unwrap_or(u64::MAX),
				written_set: self
					.written_map
					.borrow()
					.get(name)
					.cloned()
					.unwrap_or_default(),
			},
		)
	}

	pub(crate) fn keep_told(&self, planned: &PlannedCheck, end: &CheckEnd) -> io::Result<()> {
		let (Some(folder), Some(told)) = (&self.folder, &self.told) else {
			return Ok(());
		};
		let name = &planned.check.name;
		let known_set = told.check_map.get(name);
		if end.verdict == Verdict::Passed && known_set.is_some() {
			return Told::forget(folder, name);
		}
		if !end.is_failure() {
			return Ok(());
		}
		let mut key_set = self.failed_key_set(planned, end);
		if end.judged.is_some() {
			key_set.extend(known_set.into_iter().flatten());
		}
		if end.judged.is_none()
			&& planned.check.unit != UnitRule::File
			&& let PlanState::Ready(ready) = &planned.state
		{
			key_set.extend(ready.run_list.iter().map(|unit| unit.key));
		}
		if known_set == Some(&key_set) {
			return Ok(());
		}
		Told::keep(folder, name, key_set)
	}

	pub(crate) fn of(opened: &Opened) -> Self {
		let workspace = &opened.workspace;
		if !matches!(workspace.target, Target::Worktree) {
			return Self::default();
		}
		let folder = workspace.repository.worktree(&workspace.root);
		Self {
			told: Some(Told::read(&folder)),
			folder: Some(folder),
			..Self::default()
		}
	}

	pub(crate) fn wrote(&self, check: &str, path_set: &BTreeSet<PathBuf>) {
		self.written_map
			.borrow_mut()
			.entry(check.to_owned())
			.or_default()
			.extend(path_set.iter().cloned());
	}
}

fn last_outcome(end: &CheckEnd) -> Option<LastOutcome> {
	if end.origin != Origin::Run {
		return None;
	}
	match &end.verdict {
		Verdict::Broken(_) => Some(LastOutcome::Broken),
		Verdict::Cut => Some(LastOutcome::Cut),
		Verdict::Failed => Some(LastOutcome::Failed),
		Verdict::NotRun(_) | Verdict::Skipped(_) => None,
		Verdict::Passed => Some(LastOutcome::Passed),
	}
}

pub(crate) fn named_key(flight: &Key, name: &str) -> Key {
	let mut encoder = KeyEncoder::new(FAILURE_DOMAIN, FAILURE_VERSION);
	encoder.push_key(flight);
	encoder.push_text(name);
	encoder.key()
}

fn whole_key(planned: &PlannedCheck, end: &CheckEnd) -> Key {
	let mut encoder = KeyEncoder::new(FAILURE_DOMAIN, FAILURE_VERSION);
	encoder.push_text(&planned.check.name);
	match (&planned.state, &end.verdict) {
		(PlanState::Ready(ready), _) => encoder.push_key(&ready.flight()),
		(_, Verdict::Broken(breakage)) => encoder.push_text(&breakage.message),
		_ => {}
	}
	encoder.key()
}
