use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use once::Key;
use setting::Check;
use verdict::VerdictStore;
use workspace::{View, Workspace};

use crate::basis::Basis;
use crate::check_survey::CheckSurvey;
use crate::identity::Identity;
use crate::recorded_memory::RecordedMemory;
use crate::survey::Survey;
use crate::unit::key_of;
use crate::unit_key::UnitKey;
use crate::{PlanState, RecordEnd, RecordedOutcome, RecordedRun};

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
		let survey = Survey::new(*view, self.basis.exclude());
		let check_survey = CheckSurvey::new(&self.check, &survey)?;
		let identity = Identity::of(
			&check_survey,
			&ready.environment.part_map,
			self.basis.variable_set(),
		)?;
		let unit_key = UnitKey::new(&identity.key);
		if let Some(path) = self.basis.message() {
			return Ok(vec![message_key(path, &unit_key)?]);
		}
		Ok(ready
			.run_list
			.iter()
			.map(|unit| key_of(&check_survey, &unit_key, &unit.subject))
			.collect())
	}
}

fn message_key(path: &Path, unit_key: &UnitKey) -> io::Result<Option<Key>> {
	match fs::read(path) {
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		read => read.map(|content| Some(unit_key.message(&content))),
	}
}
