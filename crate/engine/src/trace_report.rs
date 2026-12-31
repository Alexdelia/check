use std::collections::BTreeSet;

use trace::{Changed, Reason, Report};

use crate::ruling::Outcome;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TraceRetry {
	Traced,
	Untraced,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Change {
	pub cause: String,
	pub is_by_chance: bool,
	pub is_lasting: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TraceReport {
	changed_set: BTreeSet<Changed>,
	refusal: Option<Reason>,
}

impl TraceReport {
	pub(crate) fn add(&mut self, report: Report, was_cut: bool) {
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

	pub(crate) fn change(&self) -> Option<Change> {
		let lasting = self.lasting();
		let shown = lasting.or_else(|| self.changed_set.first())?;
		Some(Change {
			cause: cause(shown),
			is_by_chance: lasting.is_none() && self.changed_set.contains(&Changed::Signal),
			is_lasting: lasting.is_some(),
		})
	}

	fn lasting(&self) -> Option<&Changed> {
		self.changed_set
			.iter()
			.find(|changed| !matches!(changed, Changed::AsyncRing | Changed::Signal))
	}

	pub(crate) const fn refusal(&self) -> Option<Reason> {
		self.refusal
	}

	pub(crate) fn retry(&self, outcome: Outcome, is_signal_known: bool) -> Option<TraceRetry> {
		if self.lasting().is_some() {
			return Some(TraceRetry::Untraced);
		}
		if outcome != Outcome::Passed {
			return (!self.changed_set.is_empty()).then_some(TraceRetry::Untraced);
		}
		self.changed_set
			.contains(&Changed::Signal)
			.then_some(if is_signal_known {
				TraceRetry::Untraced
			} else {
				TraceRetry::Traced
			})
	}
}

fn cause(changed: &Changed) -> String {
	match changed {
		Changed::AnyPrivilege => "a program of it can need the rights of another user".to_owned(),
		Changed::AsyncRing => "it uses io_uring".to_owned(),
		Changed::Listener | Changed::Strict => "it filters system calls itself".to_owned(),
		Changed::Privilege(program) => format!(
			"{program} needs the rights of another user",
			program = program.display()
		),
		Changed::Signal => "a signal cut a call of it".to_owned(),
		Changed::Tracer => "it traces another program".to_owned(),
	}
}
