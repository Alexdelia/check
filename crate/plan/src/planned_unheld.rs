use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use verdict::VerdictStore;
use workspace::Workspace;

use crate::recorded_memory::RecordedMemory;
use crate::unheld_file::{UnheldFile, is_made_before};
use crate::{PlanState, PlannedCheck, RecordedRun};

fn memory_of(planned: &PlannedCheck, store: &VerdictStore) -> io::Result<Option<RecordedMemory>> {
	match &planned.state {
		PlanState::Ready(ready) if planned.check.recorded => {
			RecordedMemory::read(store, &ready.identity).map(Some)
		}
		PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => Ok(None),
	}
}

fn told(planned: &PlannedCheck, unheld_list: Vec<PathBuf>) -> Vec<PathBuf> {
	let named = planned.check.counted.as_ref();
	unheld_list
		.into_iter()
		.filter(|path| !is_made_before(path) && !named.is_some_and(|rule| rule.selects(path)))
		.collect()
}

pub fn unheld_list(
	planned: &PlannedCheck,
	store: &VerdictStore,
	workspace: &Workspace,
) -> io::Result<Vec<PathBuf>> {
	let Some(unheld) = UnheldFile::of(workspace, planned.basis.used_place()) else {
		return Ok(Vec::new());
	};
	let named = planned.check.counted.iter();
	let named_list = named
		.flat_map(|rule| &rule.pattern_list)
		.map(PathBuf::from)
		.filter(|path| unheld.is_held_by_the_worktree_alone(path));
	let memory = memory_of(planned, store)?;
	Ok(memory
		.iter()
		.flat_map(RecordedMemory::trace_iter)
		.flat_map(|recorded| unheld.recorded_list(recorded))
		.chain(named_list)
		.collect())
}

pub fn unheld_recorded(
	planned: &PlannedCheck,
	store: &VerdictStore,
	workspace: &Workspace,
) -> io::Result<Vec<PathBuf>> {
	let Some(unheld) = UnheldFile::of(workspace, planned.basis.used_place()) else {
		return Ok(Vec::new());
	};
	let memory = memory_of(planned, store)?;
	let newest = memory.as_ref().and_then(RecordedMemory::newest_trace);
	Ok(told(
		planned,
		newest.map_or_default(|recorded| unheld.recorded_list(recorded)),
	))
}

#[must_use]
pub fn unheld_used(
	planned: &PlannedCheck,
	run: &RecordedRun<'_>,
	workspace: &Workspace,
) -> Vec<PathBuf> {
	UnheldFile::of(workspace, planned.basis.used_place())
		.map_or_default(|unheld| told(planned, unheld.used_list(run.trace, run.view.place)))
}

#[must_use]
pub fn unheld_wanted(
	planned: &PlannedCheck,
	run: &RecordedRun<'_>,
	workspace: &Workspace,
) -> BTreeSet<PathBuf> {
	UnheldFile::of(workspace, planned.basis.used_place())
		.map_or_default(|unheld| unheld.wanted_set(run.trace, run.view.place))
}
