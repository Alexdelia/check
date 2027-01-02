use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use plan::{PlannedCheck, ReadyCheck};
use rewrite::PolicyTask;

use crate::attempt::Attempt;
use crate::check_end::{CheckEnd, Verdict};
use crate::input_stamp::InputStamp;
use crate::moved_end::{Cause, restless_end, unproven_end};
use crate::movement::Movement;
use crate::ruling::{Case, Outcome, Ruling, ruling};
use crate::workplace::PlaceKind;
use crate::writer::Writer;

pub(crate) struct PolicyCheck<'run> {
	pub attempt: &'run Attempt,
	pub original: &'run Arc<PlannedCheck>,
	pub planned: &'run Arc<PlannedCheck>,
	pub ready: &'run ReadyCheck,
	pub stamp: Arc<InputStamp>,
	pub task: PolicyTask,
}

impl PolicyCheck<'_> {
	pub(crate) fn restless(&self, end: CheckEnd, path_set: &BTreeSet<PathBuf>) -> CheckEnd {
		restless_end(&self.planned.check, end, path_set, Cause::Unknown)
	}

	pub(crate) fn ruling(&self, movement: &Movement, end: &CheckEnd) -> Ruling {
		ruling(&Case {
			attempt: self.attempt,
			can_prove: false,
			declared_set: &self.ready.input_set,
			kind: PlaceKind::Worktree,
			movement,
			outcome: outcome(end),
			retry: None,
			writer: &Writer::default(),
		})
	}

	pub(crate) fn unproven(&self, end: CheckEnd, path_set: &BTreeSet<PathBuf>) -> CheckEnd {
		unproven_end(&self.planned.check, end, path_set)
	}
}

const fn outcome(end: &CheckEnd) -> Outcome {
	match end.verdict {
		Verdict::Failed => Outcome::Failed,
		Verdict::Passed => Outcome::Passed,
		Verdict::Broken(_) | Verdict::Cut | Verdict::NotRun(_) | Verdict::Skipped(_) => {
			Outcome::Broken
		}
	}
}
