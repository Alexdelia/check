use std::fmt::{self, Debug, Formatter};
use std::io;
use std::sync::Arc;

use environment::CheckEnvironment;
use jiff::Timestamp;
use setting::{Check, Kind, PathRegex};
use trace::StampTable;
use verdict::{JudgedChange, VerdictStore};
use workspace::{ShellState, Workspace};

use crate::basis::{Basis, message};
use crate::binary_file::BinaryFile;
use crate::check_survey::CheckSurvey;
use crate::choice::{chosen_list, early_skip};
use crate::held_file::HeldFile;
use crate::idle_choice::idle_choice_list;
use crate::outside_memory::judged_change;
use crate::own_change::own_change_set;
use crate::parallel;
use crate::stored_left_out::left_out_warning;
use crate::survey::Survey;
use crate::surveyed_state::surveyed_state;
use crate::unread_store::UnreadStore;
use crate::work::Work;
use crate::worktree_stamp::worktree_stamp;
use crate::{Plan, PlanOption, PlanState, PlannedCheck, Scope, SkipReason};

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
	pub(crate) const fn lacks_shell(&self, check: &Check) -> bool {
		matches!(self.workspace.shell, ShellState::Failed(_))
			&& !matches!(check.kind, Kind::Policy(_))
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
			idle_choice_list(check, &self.survey)?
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
			(self.workspace, &survey),
			&environment,
			own_change_set,
			&self.stamp_table,
		);
		let state = surveyed_state(self, &survey, environment, &basis, store, work)?;
		warning_list.extend(left_out_warning(check, &state, store, self.now)?);
		Ok((state, basis, warning_list))
	}
}
