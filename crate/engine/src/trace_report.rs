use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use trace::{Changed, Reason, Report, Trace};

use crate::check_end::Warning;
use crate::ruling::Outcome;

const COST_OF_A_CALL: Duration = Duration::from_micros(50);
const HUNDREDTH: u32 = 100;
const NOTABLE_COST: Duration = Duration::from_secs(2);
const TENTH: u32 = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TraceRetry {
	Traced,
	Untraced,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ChangeKind {
	ByChance,
	Lasting,
	Ring,
	TimeLimit,
}

#[derive(Clone, Debug)]
pub(crate) struct FirstRun {
	pub copied_list: Vec<(PathBuf, PathBuf)>,
	pub outcome: Outcome,
	pub root: PathBuf,
	pub started: Timestamp,
	pub trace: Option<Arc<Trace>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Change {
	pub cause: String,
	pub first: FirstRun,
	pub kind: ChangeKind,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
	pub is_over_limit: bool,
	pub is_signal_known: bool,
	pub outcome: Outcome,
	pub spent: Duration,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TraceReport {
	call_count: u64,
	changed_set: BTreeSet<Changed>,
	refusal: Option<Reason>,
}

impl Change {
	pub(crate) fn is_confirmed_by(&self, outcome: Outcome) -> bool {
		self.kind == ChangeKind::Ring && self.first.outcome == outcome
	}
}

impl TraceReport {
	pub(crate) fn add(&mut self, report: Report, was_cut: bool) {
		self.call_count = self.call_count.saturating_add(report.call_count);
		self.changed_set.extend(
			report
				.changed_list
				.into_iter()
				.filter(|changed| !was_cut || *changed != Changed::Signal),
		);
		if self.refusal.is_none() {
			self.refusal = report.trace.err();
		}
	}

	pub(crate) fn cause(&self, kind: ChangeKind, outcome: Outcome) -> String {
		match kind {
			ChangeKind::ByChance => "a signal cut a call of it".to_owned(),
			ChangeKind::Lasting => self.lasting().map_or_else(String::new, lasting_cause),
			ChangeKind::Ring => format!(
				"it {end} when io_uring was refused to {name}, and not without a trace",
				end = if outcome == Outcome::Passed {
					"passed"
				} else {
					"failed"
				},
				name = self.ring_name()
			),
			ChangeKind::TimeLimit => "it reached its time limit while it was traced".to_owned(),
		}
	}

	fn cost(&self) -> Duration {
		COST_OF_A_CALL.saturating_mul(u32::try_from(self.call_count).unwrap_or(u32::MAX))
	}

	pub(crate) fn has_change(&self) -> bool {
		!self.changed_set.is_empty()
	}

	pub(crate) fn kind(&self, seen: &Seen) -> Option<ChangeKind> {
		if self.lasting().is_some() {
			return Some(ChangeKind::Lasting);
		}
		if self.changed_set.contains(&Changed::Signal) {
			return Some(ChangeKind::ByChance);
		}
		if self.ring_list().next().is_some() {
			return Some(ChangeKind::Ring);
		}
		(seen.is_over_limit && self.cost().saturating_mul(HUNDREDTH) > seen.spent)
			.then_some(ChangeKind::TimeLimit)
	}

	fn lasting(&self) -> Option<&Changed> {
		self.changed_set
			.iter()
			.find(|changed| !matches!(changed, Changed::AsyncRing(_) | Changed::Signal))
	}

	pub(crate) fn lose(&mut self) {
		self.add(Report::not_traced(Reason::Gone, None), false);
	}

	pub(crate) const fn refusal(&self) -> Option<Reason> {
		self.refusal
	}

	pub(crate) fn retry(&self, seen: &Seen) -> Option<TraceRetry> {
		let kind = self.kind(seen)?;
		let may_be_chance = kind == ChangeKind::ByChance && seen.outcome == Outcome::Passed;
		Some(if may_be_chance && !seen.is_signal_known {
			TraceRetry::Traced
		} else {
			TraceRetry::Untraced
		})
	}

	fn ring_list(&self) -> impl Iterator<Item = &Path> {
		self.changed_set.iter().filter_map(|changed| match changed {
			Changed::AsyncRing(program) => Some(program.as_path()),
			Changed::AnyPrivilege
			| Changed::Listener
			| Changed::Privilege(_)
			| Changed::Signal
			| Changed::Strict
			| Changed::Tracer => None,
		})
	}

	fn ring_name(&self) -> String {
		self.ring_list()
			.find_map(Path::file_name)
			.map_or_else(|| "it".to_owned(), |name| name.display().to_string())
	}

	pub(crate) fn slowness(&self, outcome: Outcome, spent: Duration) -> Option<Warning> {
		let cost = self.cost();
		let is_slowed =
			outcome != Outcome::Passed && cost > NOTABLE_COST && cost.saturating_mul(TENTH) > spent;
		is_slowed.then(|| Warning {
			help: Some("list its input to run it without a trace".to_owned()),
			message: "it ran traced, which made it slower".to_owned(),
			names_check: false,
		})
	}
}

fn lasting_cause(changed: &Changed) -> String {
	match changed {
		Changed::AnyPrivilege => "a program of it can need the rights of another user".to_owned(),
		Changed::AsyncRing(_) | Changed::Signal => String::new(),
		Changed::Listener | Changed::Strict => "it filters system calls itself".to_owned(),
		Changed::Privilege(program) => format!(
			"{program} needs the rights of another user",
			program = program.display()
		),
		Changed::Tracer => "it traces another program".to_owned(),
	}
}
