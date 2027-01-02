use std::io;
use std::path::PathBuf;

use environment::CheckEnvironment;
use setting::{CacheRule, Check};
use trace::ChangedName;
use verdict::{CheckMemory, JudgedChange, VerdictStore};

use crate::age_limit::age_limit;
use crate::answer::{Answer, Trust};
use crate::basis::Basis;
use crate::blocked_state::blocked_state;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::identity::Identity;
use crate::message_unit::message_unit;
use crate::missing_program::missing_program_list;
use crate::outside_memory::OutsideMemory;
use crate::planner::Planner;
use crate::promise::promise_text;
use crate::ready_draft::ReadyDraft;
use crate::recorded_memory::{RecordedMemory, Validity};
use crate::recorded_reason::recorded_reason;
use crate::unit::{Unit, unit_list};
use crate::unit_key::UnitKey;
use crate::unread_store::UnreadStore;
use crate::work::Work;
use crate::{Block, PlanState, Reason, SkipReason};

const PYTHON_END: &str = "py";

fn answer<'unit>(
	planner: &Planner<'_>,
	check: &Check,
	unit_list: Vec<Unit<'unit>>,
	identity: &Identity<'_>,
	recorded: Option<(&RecordedMemory, &Basis, &Validity)>,
	store: Option<&VerdictStore>,
) -> io::Result<Answer<'unit>> {
	let memory = store
		.map(|known| memory(planner, check, identity, known))
		.transpose()?
		.flatten();
	let trust = match recorded {
		None => Trust::FULL,
		Some(_) if memory.is_none() => Trust::default(),
		Some((known, basis, validity)) => {
			known.trust_in(planner.workspace, basis.used_place(), validity)
		}
	};
	let mut answer = Answer::of(unit_list, memory.as_ref(), planner.now, trust)?;
	if recorded.is_some() && trust.pass && planner.survey.view.is_disk {
		answer.pass_all();
	}
	Ok(answer)
}

fn block(
	planner: &Planner<'_>,
	environment: &CheckEnvironment,
	identity: &Identity<'_>,
) -> Option<Block> {
	if planner.lacks_shell(identity.check()) {
		return Some(Block::Shell);
	}
	let missing_list = missing_program_list(environment);
	if missing_list.is_empty() {
		identity.draft.missing_file.clone().map(Block::MissingFile)
	} else {
		Some(Block::MissingProgram(missing_list))
	}
}

fn changed_input(
	planner: &Planner<'_>,
	check: &Check,
	recorded: Option<&RecordedMemory>,
	basis: &Basis,
	answer: &Answer<'_>,
) -> (Option<Reason>, Vec<PathBuf>) {
	let Some(memory) = recorded.filter(|_| !answer.run_list.is_empty()) else {
		return (None, Vec::new());
	};
	let changed_list = memory.changed_name_list(planner.workspace, basis.used_place());
	let reason = recorded_reason(&changed_list, planner.workspace, basis.used_place())
		.filter(|_| !planner.option.force)
		.map(|found| memory.with_way_out(found, check, basis.used_place()));
	(reason, changed_source_list(&changed_list))
}

fn changed_source_list(changed_list: &[ChangedName]) -> Vec<PathBuf> {
	changed_list
		.iter()
		.filter_map(|name| match name {
			ChangedName::Listed(path) | ChangedName::LookedAt(path) | ChangedName::Path(path) => {
				Some(path)
			}
			ChangedName::Address(_) | ChangedName::Program(_) | ChangedName::Repository => None,
		})
		.filter(|path| path.extension().is_some_and(|end| end == PYTHON_END))
		.cloned()
		.collect()
}

fn memory(
	planner: &Planner<'_>,
	check: &Check,
	identity: &Identity<'_>,
	store: &VerdictStore,
) -> io::Result<Option<CheckMemory>> {
	if planner.option.force || check.cache == CacheRule::Never {
		return Ok(None);
	}
	store
		.memory(&identity.key, age_limit(check.cache))
		.map(Some)
}

pub(crate) fn surveyed_state(
	planner: &Planner<'_>,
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
	let is_disk = planner.survey.view.is_disk;
	let known_outside = OutsideMemory::read(store, work.in_place)?;
	let scope = CheckScope {
		has_lost_outside: known_outside.is_gone(&outside, planner.change.as_ref(), is_disk),
		identity: &identity,
		is_narrowed: planner.option.is_narrowed(),
		outside: &outside,
		scope: &planner.scope,
		survey,
		workspace: planner.workspace,
	};
	let is_whole = basis.message().is_none() && scope.is_whole();
	let unit_list = touched_list(planner, &scope, is_whole, recorded.as_ref(), basis)?;
	if unit_list.is_empty() {
		return Ok(PlanState::Skipped(SkipReason::Untouched));
	}
	if let Some(block) = block(planner, &environment, &identity) {
		return Ok(blocked_state(check, block, planner.workspace));
	}
	let validity = validity(planner, &identity, &environment, &unit_list);
	let known = recorded.as_ref().map(|memory| (memory, basis, &validity));
	let mut answer = answer(planner, check, unit_list, &identity, known, store)
		.map_err(|error| UnreadStore::error(planner.store, error))?;
	let held_map = answer.leave_binary_out(survey, &planner.binary, &planner.held)?;
	if answer.is_empty() {
		return Ok(PlanState::Skipped(SkipReason::NoFile));
	}
	let (input, changed_source_list) =
		changed_input(planner, check, recorded.as_ref(), basis, &answer);
	let whole_change = whole_change(planner, is_whole && !scope.is_narrowed);
	ReadyDraft {
		answer,
		changed_source_list,
		environment,
		held_map,
		identity: &identity,
		input,
		is_forced: planner.option.force,
		outside: known_outside.with(&outside, whole_change, is_disk),
		promise: validity.promise,
		store,
		survey,
		work: work.anywhere,
	}
	.ready()
	.map(|ready| PlanState::Ready(Box::new(ready)))
}

fn touched_list<'unit>(
	planner: &Planner<'_>,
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
		touches(planner, scope, recorded, basis)
	}))
}

fn touches(
	planner: &Planner<'_>,
	scope: &CheckScope<'_>,
	recorded: Option<&RecordedMemory>,
	basis: &Basis,
) -> bool {
	recorded.map_or_else(
		|| scope.touches_project(),
		|memory| {
			if memory.proves_no_pass() {
				scope.touches_project() || !planner.scope.touched_set.is_empty()
			} else {
				memory.touches(
					planner.workspace,
					basis.used_place(),
					&planner.scope.touched_set,
				)
			}
		},
	)
}

fn validity(
	planner: &Planner<'_>,
	identity: &Identity<'_>,
	environment: &CheckEnvironment,
	unit_list: &[Unit<'_>],
) -> Validity {
	let check = identity.check();
	Validity {
		limit: age_limit(check.cache),
		now: planner.now,
		promise: promise_text(
			check,
			environment,
			&identity.draft.promised_map,
			unit_list.first().map(|unit| &unit.key),
		),
	}
}

fn whole_change<'plan>(planner: &'plan Planner<'_>, is_whole: bool) -> Option<&'plan JudgedChange> {
	planner.change.as_ref().filter(|_| is_whole)
}
