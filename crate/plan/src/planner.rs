use std::fmt::{self, Debug, Formatter};
use std::io;
use std::sync::Arc;

use environment::CheckEnvironment;
use jiff::Timestamp;
use setting::{CacheRule, Check, Kind, PathRegex};
use trace::StampTable;
use verdict::{CheckMemory, JudgedChange, VerdictStore};
use workspace::{ShellState, Workspace};

use crate::age_limit::age_limit;
use crate::answer::{Answer, Trust};
use crate::basis::{Basis, message};
use crate::binary_file::BinaryFile;
use crate::blocked_state::blocked_state;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::choice::{chosen_list, early_skip};
use crate::held_file::HeldFile;
use crate::identity::Identity;
use crate::idle_glob::idle_glob_list;
use crate::message_unit::message_unit;
use crate::missing_program::missing_program_list;
use crate::outside_memory::{OutsideMemory, judged_change};
use crate::own_change::own_change_set;
use crate::parallel;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::RecordedMemory;
use crate::survey::Survey;
use crate::unit::{Unit, unit_list};
use crate::unit_key::UnitKey;
use crate::unread_store::UnreadStore;
use crate::work::Work;
use crate::worktree_stamp::worktree_stamp;
use crate::{Block, Plan, PlanOption, PlanState, PlannedCheck, Scope, SkipReason};

pub(crate) type EnvironmentLookup<'plan> =
	dyn Fn(&Check) -> io::Result<CheckEnvironment> + Sync + 'plan;

pub(crate) struct Planner<'plan> {
	pub binary: BinaryFile,
	pub change: Option<JudgedChange>,
	pub environment: &'plan EnvironmentLookup<'plan>,
	pub held: HeldFile,
	pub now: Timestamp,
	pub option: &'plan PlanOption,
	pub scope: Scope,
	pub stamp_table: Arc<StampTable>,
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
		let scope = Scope::of(workspace, option)?;
		Ok(Self {
			binary: BinaryFile::default(),
			change: judged_change(workspace, &scope),
			environment,
			held: HeldFile::default(),
			now,
			option,
			scope,
			stamp_table: Arc::new(worktree_stamp(workspace, now)),
			store,
			survey: Survey::new(workspace.view(), &workspace.project.exclude)
				.with_memory(&workspace.repository.selection()),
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
		self.survey.keep_selection();
		let _: Option<()> = self.stamp_table.keep().ok();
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
		let mut warning_list = if message.is_some() {
			Vec::new()
		} else {
			idle_glob_list(check, &self.survey)?
		};
		let survey = CheckSurvey::new(check, &self.survey)?;
		warning_list.extend(check.file.regex_iter().filter_map(PathRegex::warning));
		if message.is_none() && survey.holds_nothing() {
			let state = PlanState::Skipped(SkipReason::NoFile);
			return Ok((state, Basis::default(), warning_list));
		}
		let environment = if self.lacks_shell(check) {
			CheckEnvironment::default()
		} else {
			(self.environment)(check)?
		};
		warning_list.extend(environment.warning_list.iter().cloned());
		let work = Work::of(self.workspace, &check.name);
		let own_change_set = own_change_set(store, &work.anywhere, check, self.now)?;
		let basis = Basis::new(
			self.workspace,
			&environment,
			own_change_set,
			&self.stamp_table,
		);
		let state = self.surveyed_state(&survey, environment, &basis, store, work)?;
		Ok((state, basis, warning_list))
	}

	fn surveyed_state(
		&self,
		survey: &CheckSurvey<'_>,
		environment: CheckEnvironment,
		basis: &Basis,
		store: Option<&VerdictStore>,
		work: Work,
	) -> io::Result<PlanState> {
		let check = survey.check;
		let identity = Identity::of(survey, &environment.part_map, basis)?;
		let recorded = RecordedMemory::of(check, &identity.key, store)?;
		let outside = survey.outside().with(&identity.draft.outside);
		let is_disk = self.survey.view.is_disk;
		let known_outside = OutsideMemory::read(store, work.in_place)?;
		let scope = CheckScope {
			has_lost_outside: known_outside.is_gone(&outside, self.change.as_ref(), is_disk),
			identity: &identity,
			is_narrowed: self.option.is_narrowed(),
			outside: &outside,
			scope: &self.scope,
			survey,
			workspace: self.workspace,
		};
		let is_whole = basis.message().is_none() && scope.is_whole();
		let unit_list = self.touched_list(&scope, is_whole, recorded.as_ref(), basis)?;
		if unit_list.is_empty() {
			return Ok(PlanState::Skipped(SkipReason::Untouched));
		}
		if let Some(block) = self.block(&environment, &identity) {
			return Ok(blocked_state(check, block, self.workspace));
		}
		let whole_change = self
			.change
			.as_ref()
			.filter(|_| is_whole && !scope.is_narrowed);
		let known = recorded.as_ref().map(|memory| (memory, basis));
		let mut answer = self
			.answer(check, unit_list, &identity, known, store)
			.map_err(|error| UnreadStore::error(self.store, error))?;
		let held_map = answer.leave_binary_out(survey, &self.binary, &self.held)?;
		if answer.is_empty() {
			return Ok(PlanState::Skipped(SkipReason::NoFile));
		}
		ReadyDraft {
			answer,
			environment,
			held_map,
			identity: &identity,
			is_forced: self.option.force,
			outside: known_outside.with(&outside, whole_change, is_disk),
			store,
			survey,
			work: work.anywhere,
		}
		.ready()
		.map(|ready| PlanState::Ready(Box::new(ready)))
	}

	fn touched_list<'unit>(
		&self,
		scope: &CheckScope<'unit>,
		is_whole: bool,
		recorded: Option<&RecordedMemory>,
		basis: &'unit Basis,
	) -> io::Result<Vec<Unit<'unit>>> {
		if let Some(path) = basis.message() {
			let unit_key = UnitKey::new(&scope.identity.key);
			return message_unit(path, &unit_key).map(|unit| vec![unit]);
		}
		Ok(unit_list(scope, is_whole, || {
			self.touches(scope, recorded, basis)
		}))
	}

	fn touches(
		&self,
		scope: &CheckScope<'_>,
		recorded: Option<&RecordedMemory>,
		basis: &Basis,
	) -> bool {
		recorded.map_or_else(
			|| scope.touches_project(),
			|memory| memory.touches(self.workspace, basis.unrecorded(), &self.scope.touched_set),
		)
	}
}
