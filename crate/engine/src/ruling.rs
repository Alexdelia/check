use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::attempt::Attempt;
use crate::movement::Movement;
use crate::trace_report::TraceRetry;
use crate::workplace::PlaceKind;
use crate::writer::Writer;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
	Broken,
	Failed,
	Passed,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Case<'call> {
	pub attempt: &'call Attempt,
	pub can_prove: bool,
	pub declared_set: &'call BTreeSet<PathBuf>,
	pub kind: PlaceKind,
	pub movement: &'call Movement,
	pub outcome: Outcome,
	pub retry: Option<TraceRetry>,
	pub writer: &'call Writer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Ruling {
	AgainInDoubt,
	AgainInSnapshot,
	AgainUnwatched,
	AgainWatched,
	AgainWhole,
	Blamed(BTreeSet<PathBuf>),
	Counted,
	Proof(BTreeSet<PathBuf>),
	Restless(BTreeSet<PathBuf>),
	Unstored(BTreeSet<PathBuf>),
}

impl Case<'_> {
	fn blamed_set(&self) -> BTreeSet<PathBuf> {
		let is_in_doubt = self.is_in_doubt();
		let is_sure = self.attempt.is_last() || self.kind == PlaceKind::Snapshot;
		let is_blamable = match self.outcome {
			Outcome::Broken => false,
			Outcome::Failed => is_in_doubt,
			Outcome::Passed => true,
		};
		let is_own = |path: &PathBuf| {
			self.writer.own_set.contains(path) || self.writer.lost_set.contains(path)
		};
		let is_declared = |path: &PathBuf| self.declared_set.contains(path);
		let changed_now = self
			.movement
			.changed_set
			.iter()
			.filter(|path| is_sure || !is_declared(path));
		let changed_before = self
			.attempt
			.changed_set
			.iter()
			.filter(|path| !is_declared(path));
		changed_now
			.chain(changed_before)
			.filter(|path| is_blamable && is_own(path))
			.cloned()
			.collect()
	}

	fn is_in_doubt(&self) -> bool {
		!self.movement.moved_unit_set.is_empty()
			|| !self.unowned_touch_set().is_empty()
			|| (!self.attempt.is_last() && !self.movement.unexplained_folder_set.is_empty())
	}

	fn is_open_since_before(&self, path: &PathBuf) -> bool {
		self.movement.written_set.contains(path)
			|| (self.kind == PlaceKind::Worktree && !self.declared_set.contains(path))
	}

	fn kept_touch_set(&self) -> BTreeSet<PathBuf> {
		let own_touch_set = self.movement.touched_set.intersection(&self.writer.own_set);
		own_touch_set
			.filter(|path| !self.writer.replaced_set.contains(*path))
			.cloned()
			.collect()
	}

	fn unexplained_set(&self) -> BTreeSet<PathBuf> {
		if self.outcome != Outcome::Passed {
			return BTreeSet::new();
		}
		let earlier = self
			.attempt
			.changed_set
			.iter()
			.filter(|path| self.is_open_since_before(path));
		self.writer
			.unknown_set(self.movement.changed_set.iter().chain(earlier))
	}

	fn unowned_touch_set(&self) -> BTreeSet<PathBuf> {
		self.movement
			.touched_set
			.difference(&self.writer.own_set)
			.cloned()
			.collect()
	}
}

pub(crate) fn ruling(case: &Case<'_>) -> Ruling {
	let blamed_set = case.blamed_set();
	if !blamed_set.is_empty() {
		return Ruling::Blamed(blamed_set);
	}
	let is_last = case.attempt.is_last();
	if case.is_in_doubt() {
		return match case.kind {
			PlaceKind::StandIn => Ruling::AgainInSnapshot,
			PlaceKind::Snapshot | PlaceKind::Worktree if is_last => without_verdict(case),
			PlaceKind::Snapshot | PlaceKind::Worktree => Ruling::AgainInDoubt,
		};
	}
	match case.retry {
		Some(TraceRetry::Traced) => return Ruling::AgainWatched,
		Some(TraceRetry::Untraced) => return Ruling::AgainUnwatched,
		None => {}
	}
	let kept_touch_set = case.kept_touch_set();
	let unexplained_set = case.unexplained_set();
	if unexplained_set.is_empty() {
		let is_open =
			!kept_touch_set.is_empty() || !case.movement.unexplained_folder_set.is_empty();
		return if is_open && case.outcome != Outcome::Broken {
			Ruling::Unstored(kept_touch_set)
		} else {
			Ruling::Counted
		};
	}
	let is_provable = case.can_prove && !case.writer.is_settled;
	match case.kind {
		PlaceKind::Snapshot if is_provable && !is_last => Ruling::AgainWhole,
		PlaceKind::StandIn => Ruling::AgainInSnapshot,
		PlaceKind::Worktree if is_provable && kept_touch_set.is_empty() => {
			Ruling::Proof(unexplained_set)
		}
		PlaceKind::Snapshot | PlaceKind::Worktree => {
			Ruling::Unstored(&unexplained_set | &kept_touch_set)
		}
	}
}

fn without_verdict(case: &Case<'_>) -> Ruling {
	if case.outcome == Outcome::Broken {
		return Ruling::Counted;
	}
	let touched_set = case.unowned_touch_set();
	let is_unprovable = !case.can_prove && !case.writer.is_settled;
	if is_unprovable
		&& case.movement.moved_unit_set.is_empty()
		&& touched_set.is_subset(&case.attempt.written_set)
	{
		return Ruling::Unstored(touched_set);
	}
	Ruling::Restless(if case.movement.moved_unit_set.is_empty() {
		touched_set
	} else {
		case.movement.moved_set.clone()
	})
}
