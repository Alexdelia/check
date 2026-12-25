use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

use environment::CheckEnvironment;
use jiff::Timestamp;
use once::KeyEncoder;
use setting::{CacheRule, Check, Kind};
use verdict::{CheckMemory, VerdictStore};
use workspace::{ShellState, Workspace};

use crate::answer::Answer;
use crate::basis::{Basis, message};
use crate::binary_file::BinaryFile;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::choice::{chosen_list, early_skip};
use crate::identity::Identity;
use crate::idle_glob::idle_glob_list;
use crate::parallel;
use crate::part_draft::FORMAT_VERSION;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::RecordedMemory;
use crate::survey::Survey;
use crate::unit::{Unit, UnitPlace, unit_list};
use crate::unit_key::UnitKey;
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
	) -> io::Result<Answer<'unit>> {
		let memory = self.memory(check, identity)?;
		let mut answer = Answer::of(unit_list, memory.as_ref(), self.now)?;
		if let Some((known, basis)) = recorded
			&& memory.is_some()
			&& check.cache == CacheRule::Content
			&& !answer.run_list.is_empty()
			&& self.survey.view.is_disk
			&& known.holds(
				&self.survey.view,
				&basis.unrecorded().at(self.survey.view.place, &[]),
			) {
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

	fn memory(&self, check: &Check, identity: &Identity<'_>) -> io::Result<Option<CheckMemory>> {
		if self.option.force || check.cache == CacheRule::Never {
			return Ok(None);
		}
		self.store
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
			plan.warning_list.extend(warning_list);
		}
		plan.scope = self.scope;
		Ok(plan)
	}

	fn planned(&self, check: &Check) -> io::Result<(PlannedCheck, Vec<String>)> {
		let (state, basis, warning_list) = self.state(check).map_err(|error| {
			io::Error::new(
				error.kind(),
				format!("check '{name}': {error}", name = check.name),
			)
		})?;
		let planned = PlannedCheck {
			basis,
			check: check.clone(),
			state,
		};
		Ok((planned, warning_list))
	}

	fn state(&self, check: &Check) -> io::Result<(PlanState, Basis, Vec<String>)> {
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
		let basis = Basis::new(self.workspace, &environment);
		let state = self.surveyed_state(&survey, environment, &basis)?;
		Ok((state, basis, warning_list))
	}

	fn surveyed_state(
		&self,
		survey: &CheckSurvey<'_>,
		environment: CheckEnvironment,
		basis: &Basis,
	) -> io::Result<PlanState> {
		let check = survey.check;
		let identity = Identity::of(survey, &environment.part_map, basis.variable_set())?;
		let recorded = check
			.recorded
			.then(|| RecordedMemory::read(self.store, &identity.key))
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
		let mut answer = self.answer(check, unit_list, &identity, known)?;
		answer.leave_binary_out(survey, &self.binary);
		let mut work = KeyEncoder::new(WORK_DOMAIN, FORMAT_VERSION);
		work.push_key(&self.workspace.repository.id);
		work.push_text(&check.name);
		ReadyDraft {
			answer,
			environment,
			identity: &identity,
			is_forced: self.option.force,
			store: self.store,
			survey,
			work: work.key(),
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
			is_narrowed: !self.option.path_list.is_empty(),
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
}

pub(crate) const fn age_limit(cache: CacheRule) -> Option<Duration> {
	match cache {
		CacheRule::Content | CacheRule::Never => None,
		CacheRule::For(limit) => Some(limit),
	}
}

fn message_unit<'unit>(path: &'unit Path, unit_key: &UnitKey) -> io::Result<Unit<'unit>> {
	let content = fs::read(path).map_err(|error| {
		io::Error::new(
			error.kind(),
			format!("{path}: {error}", path = path.display()),
		)
	})?;
	Ok(Unit {
		key: unit_key.message(&content),
		place: UnitPlace::Message(path),
	})
}

fn missing_program_list(environment: &CheckEnvironment) -> Vec<String> {
	environment
		.missing_list
		.iter()
		.filter(|name| !name.contains(setting::FILE_PLACEHOLDER))
		.cloned()
		.collect()
}
