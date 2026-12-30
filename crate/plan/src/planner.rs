use std::fmt::{self, Debug, Formatter};
use std::io;

use environment::CheckEnvironment;
use jiff::Timestamp;
use once::{Key, KeyEncoder};
use setting::{CacheRule, Check, Kind};
use verdict::{CheckMemory, VerdictStore};
use workspace::{ShellState, Workspace};

use crate::age_limit::age_limit;
use crate::answer::{Answer, Trust};
use crate::basis::{Basis, message};
use crate::binary_file::BinaryFile;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::choice::{chosen_list, early_skip};
use crate::identity::Identity;
use crate::idle_glob::idle_glob_list;
use crate::message_unit::message_unit;
use crate::own_change::own_change_key;
use crate::parallel;
use crate::part_draft::FORMAT_VERSION;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::RecordedMemory;
use crate::survey::Survey;
use crate::unit::{Unit, unit_list};
use crate::unit_key::UnitKey;
use crate::unread_store::UnreadStore;
use crate::{Block, Plan, PlanOption, PlanState, PlannedCheck, Scope, SkipReason};

const WORK_DOMAIN: &str = "check work";

pub(crate) type EnvironmentLookup<'plan> =
	dyn Fn(&Check) -> io::Result<CheckEnvironment> + Sync + 'plan;

pub(crate) struct Planner<'plan> {
	pub binary: BinaryFile,
	pub environment: &'plan EnvironmentLookup<'plan>,
	pub now: Timestamp,
	pub option: &'plan PlanOption,
	pub scope: Scope,
	pub store: &'plan VerdictStore,
	pub survey: Survey<'plan>,
	pub workspace: &'plan Workspace,
}

impl Debug for Planner<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Planner")
			.field("option", &self.option)
			.finish_non_exhaustive()
	}
}

impl<'plan> Planner<'plan> {
	fn answer<'unit>(
		&self,
		check: &Check,
		unit_list: Vec<Unit<'unit>>,
		identity: &Identity<'_>,
		recorded: Option<(&RecordedMemory, &Basis)>,
		store: Option<&VerdictStore>,
	) -> io::Result<Answer<'unit>> {
		let memory = store
			.map(|known| self.memory(check, identity, known))
			.transpose()?
			.flatten();
		let trust = match recorded {
			None => Trust::FULL,
			Some(_) if memory.is_none() => Trust::default(),
			Some((known, basis)) => known.trust_in(self.workspace, basis.unrecorded()),
		};
		let mut answer = Answer::of(unit_list, memory.as_ref(), self.now, trust)?;
		if recorded.is_some()
			&& trust.pass
			&& check.cache == CacheRule::Content
			&& self.survey.view.is_disk
		{
			answer.pass_all();
		}
		Ok(answer)
	}

	fn block(&self, environment: &CheckEnvironment, identity: &Identity<'_>) -> Option<Block> {
		if self.lacks_shell(identity.check()) {
			return Some(Block::Shell);
		}
		let missing_list = missing_program_list(environment);
		if missing_list.is_empty() {
			identity.draft.missing_file.clone().map(Block::MissingFile)
		} else {
			Some(Block::MissingProgram(missing_list))
		}
	}

	const fn lacks_shell(&self, check: &Check) -> bool {
		matches!(self.workspace.shell, ShellState::Failed(_))
			&& !matches!(check.kind, Kind::Policy(_))
	}

	fn memory(
		&self,
		check: &Check,
		identity: &Identity<'_>,
		store: &VerdictStore,
	) -> io::Result<Option<CheckMemory>> {
		if self.option.force || check.cache == CacheRule::Never {
			return Ok(None);
		}
		store
			.memory(&identity.key, age_limit(check.cache))
			.map(Some)
	}

	pub(crate) fn new(
		workspace: &'plan Workspace,
		option: &'plan PlanOption,
		store: &'plan VerdictStore,
		now: Timestamp,
		environment: &'plan EnvironmentLookup<'plan>,
	) -> io::Result<Self> {
		Ok(Self {
			binary: BinaryFile::default(),
			environment,
			now,
			option,
			scope: Scope::of(workspace, option)?,
			store,
			survey: Survey::new(workspace.view(), &workspace.project.exclude),
			workspace,
		})
	}

	pub(crate) fn plan(self) -> io::Result<Plan> {
		let chosen = chosen_list(self.workspace, self.option)?;
		let outcome_list = parallel::map(&chosen, |check| self.planned(check));
		let mut plan = Plan::default();
		for outcome in outcome_list {
			let (planned, warning_list) = outcome?;
			plan.check_list.push(planned);
			for warning in warning_list {
				if !plan.warning_list.contains(&warning) {
					plan.warning_list.push(warning);
				}
			}
		}
		plan.scope = self.scope;
		Ok(plan)
	}

	fn planned(&self, check: &Check) -> io::Result<(PlannedCheck, Vec<String>)> {
		let (state, basis, warning_list) = self
			.state(check, Some(self.store))
			.or_else(|error| {
				let warning = UnreadStore::warning(&error).ok_or(error)?;
				let (state, basis, mut warning_list) = self.state(check, None)?;
				warning_list.push(warning);
				Ok((state, basis, warning_list))
			})
			.map_err(|error: io::Error| {
				io::Error::new(
					error.kind(),
					format!("check '{name}': {error}", name = check.name),
				)
			})?;
		let planned = PlannedCheck {
			basis: basis.within(self.option),
			check: check.clone(),
			state,
		};
		Ok((planned, warning_list))
	}

	fn state(
		&self,
		check: &Check,
		store: Option<&VerdictStore>,
	) -> io::Result<(PlanState, Basis, Vec<String>)> {
		if let Some(reason) = early_skip(check, self.workspace, self.option) {
			return Ok((PlanState::Skipped(reason), Basis::default(), Vec::new()));
		}
		let message = message(self.workspace);
		let warning_list = if message.is_some() {
			Vec::new()
		} else {
			idle_glob_list(check, &self.survey)?
		};
		let survey = CheckSurvey::new(check, &self.survey)?;
		if message.is_none() && survey.holds_nothing() {
			let state = PlanState::Skipped(SkipReason::NoFile);
			return Ok((state, Basis::default(), warning_list));
		}
		let environment = if self.lacks_shell(check) {
			CheckEnvironment::default()
		} else {
			(self.environment)(check)?
		};
		let work = self.work(check);
		let own_change_set = store
			.map(|known| {
				known
					.path_set(&own_change_key(&work, check), self.now)
					.map_err(|error| UnreadStore::error(known, error))
			})
			.transpose()?
			.flatten()
			.unwrap_or_default();
		let basis = Basis::new(self.workspace, &environment, own_change_set);
		let state = self.surveyed_state(&survey, environment, &basis, store)?;
		Ok((state, basis, warning_list))
	}

	fn surveyed_state(
		&self,
		survey: &CheckSurvey<'_>,
		environment: CheckEnvironment,
		basis: &Basis,
		store: Option<&VerdictStore>,
	) -> io::Result<PlanState> {
		let check = survey.check;
		let identity = Identity::of(survey, &environment.part_map, basis)?;
		let recorded = check
			.recorded
			.then(|| {
				store.map_or_else(
					|| Ok(RecordedMemory::default()),
					|known| {
						RecordedMemory::read(known, &identity.key)
							.map_err(|error| UnreadStore::error(known, error))
					},
				)
			})
			.transpose()?;
		let unit_list = match basis.message() {
			Some(path) => vec![message_unit(path, &UnitKey::new(&identity.key))?],
			None => self.unit_list(survey, &identity, recorded.as_ref()),
		};
		if unit_list.is_empty() {
			return Ok(PlanState::Skipped(SkipReason::Untouched));
		}
		if let Some(block) = self.block(&environment, &identity) {
			return Ok(PlanState::Blocked(block));
		}
		let known = recorded.as_ref().map(|memory| (memory, basis));
		let mut answer = self
			.answer(check, unit_list, &identity, known, store)
			.map_err(|error| UnreadStore::error(self.store, error))?;
		answer.leave_binary_out(survey, &self.binary);
		ReadyDraft {
			answer,
			environment,
			identity: &identity,
			is_forced: self.option.force,
			store,
			survey,
			work: self.work(check),
		}
		.ready()
		.map(|ready| PlanState::Ready(Box::new(ready)))
	}

	fn unit_list<'unit>(
		&self,
		survey: &CheckSurvey<'unit>,
		identity: &Identity<'_>,
		recorded: Option<&RecordedMemory>,
	) -> Vec<Unit<'unit>> {
		let scope = CheckScope {
			identity,
			is_narrowed: self.option.is_narrowed(),
			scope: &self.scope,
			survey,
			workspace: self.workspace,
		};
		let unit_key = UnitKey::new(&identity.key);
		unit_list(survey, &scope, &unit_key, || {
			recorded.map_or_else(
				|| scope.touches_project(),
				|memory| memory.touches(&self.scope.touched_set),
			)
		})
	}

	fn work(&self, check: &Check) -> Key {
		let mut encoder = KeyEncoder::new(WORK_DOMAIN, FORMAT_VERSION);
		encoder.push_key(&self.workspace.repository.id);
		encoder.push_text(&check.name);
		encoder.key()
	}
}

fn missing_program_list(environment: &CheckEnvironment) -> Vec<String> {
	environment
		.missing_list
		.iter()
		.filter(|name| !name.contains(setting::FILE_PLACEHOLDER))
		.cloned()
		.collect()
}
