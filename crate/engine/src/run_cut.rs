use std::cell::{Cell, OnceCell};
use std::future;
use std::time::Duration;

use capture::LocalFuture;
use clock::Clock;
use proc::Session;
use tokio::sync::Notify;

const TIME_TO_END: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CutRule {
	pub after_failure: Option<Duration>,
	pub limit: Option<Duration>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CutReason {
	FirstFailure,
	Interrupt,
	TimeLimit,
}

pub(crate) trait Interruption {
	fn interrupted(&self) -> LocalFuture<'_, ()>;

	fn is_interrupted(&self) -> bool;
}

pub(crate) struct RunCut<'run> {
	clock: &'run dyn Clock,
	failed_at: Cell<Option<Duration>>,
	failure: Notify,
	interruption: &'run dyn Interruption,
	limit_at: Option<Duration>,
	reason: OnceCell<CutReason>,
	rule: CutRule,
}

impl Interruption for Session<'_> {
	fn interrupted(&self) -> LocalFuture<'_, ()> {
		self.cancelled()
	}

	fn is_interrupted(&self) -> bool {
		self.proceed().is_err()
	}
}

impl<'run> RunCut<'run> {
	fn deadline(&self) -> Option<(Duration, CutReason)> {
		let after_failure = self
			.failed_at
			.get()
			.zip(self.rule.after_failure)
			.map(|(failed_at, wait)| (failed_at.saturating_add(wait), CutReason::FirstFailure));
		let limit = self.limit_at.map(|at| (at, CutReason::TimeLimit));
		after_failure
			.into_iter()
			.chain(limit)
			.min_by_key(|(at, _)| *at)
	}

	pub(crate) fn due(&self) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			loop {
				let failure = self.failure.notified();
				if self.reason().is_some() {
					return;
				}
				tokio::select! {
					biased;
					() = self.interruption.interrupted() => {}
					() = failure => {}
					() = self.rung() => {}
				}
			}
		})
	}

	pub(crate) fn failed(&self, is_new: bool) {
		let waits_for_nothing = self.rule.after_failure == Some(Duration::ZERO);
		if self.failed_at.get().is_none() && (is_new || waits_for_nothing) {
			self.failed_at.set(Some(self.clock.elapsed()));
			self.failure.notify_waiters();
		}
	}

	pub(crate) fn is_due(&self) -> bool {
		self.reason().is_some()
	}

	pub(crate) fn is_interrupted(&self) -> bool {
		self.interruption.is_interrupted()
	}

	pub(crate) fn new(
		interruption: &'run dyn Interruption,
		clock: &'run dyn Clock,
		rule: CutRule,
		spent: Duration,
	) -> Self {
		Self {
			clock,
			failed_at: Cell::new(None),
			failure: Notify::new(),
			interruption,
			limit_at: rule.limit.map(|limit| {
				clock
					.elapsed()
					.saturating_add(limit.saturating_sub(TIME_TO_END).saturating_sub(spent))
			}),
			reason: OnceCell::new(),
			rule,
		}
	}

	pub(crate) fn reason(&self) -> Option<CutReason> {
		if let Some(known) = self.reason.get() {
			return Some(*known);
		}
		let found = if self.interruption.is_interrupted() {
			CutReason::Interrupt
		} else {
			self.deadline()
				.filter(|(at, _)| self.clock.elapsed() >= *at)
				.map(|(_, reason)| reason)?
		};
		Some(*self.reason.get_or_init(|| found))
	}

	pub(crate) const fn rule(&self) -> CutRule {
		self.rule
	}

	fn rung(&self) -> LocalFuture<'_, ()> {
		match self.deadline() {
			Some((at, _)) => self.clock.sleep_until(at),
			None => Box::pin(future::pending()),
		}
	}
}
