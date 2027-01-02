use std::io;
use std::path::{Path, PathBuf};

use crate::{OutwardDifference, PlanState, PlannedCheck, RecordedRun};

pub fn foreign_input(planned: &PlannedCheck, run: &RecordedRun<'_>) -> io::Result<Option<PathBuf>> {
	run.foreign_input(planned.basis.used_place())
}

#[must_use]
pub fn neighbor_list(planned: &PlannedCheck, worktree: &Path, cache: &Path) -> Vec<PathBuf> {
	let PlanState::Ready(ready) = &planned.state else {
		return Vec::new();
	};
	ready.outward.neighbor_list(worktree, cache, &|path| {
		planned.basis.used_place().is_in_cargo_home(path)
	})
}

pub fn outward_difference(
	planned: &PlannedCheck,
	worktree: &Path,
	place: &Path,
) -> io::Result<Option<OutwardDifference>> {
	let PlanState::Ready(ready) = &planned.state else {
		return Ok(None);
	};
	ready.outward.difference(worktree, place, &|path| {
		planned.basis.used_place().is_in_cargo_home(path)
	})
}
