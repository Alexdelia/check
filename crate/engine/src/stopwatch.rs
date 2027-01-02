use std::cell::Cell;
use std::future;
use std::time::Duration;

use capture::LocalFuture;
use clock::Clock;

use crate::idle_limit::{IdleLimit, WorkOfProcesses};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TimeLimit {
	Silent(Duration),
	Whole(Duration),
}

pub(crate) struct Stopwatch<'run> {
	active: Cell<usize>,
	clock: &'run dyn Clock,
	idle: IdleLimit<'run>,
	limit: TimeLimit,
	since: Cell<Duration>,
	spent: Cell<Duration>,
}

pub(crate) struct Running<'watch> {
	watch: &'watch Stopwatch<'watch>,
}

impl Drop for Running<'_> {
	fn drop(&mut self) {
		let watch = self.watch;
		watch.active.set(watch.active.get().saturating_sub(1));
		if watch.active.get() == 0 {
			let turn = watch.clock.elapsed().saturating_sub(watch.since.get());
			watch.spent.set(watch.spent.get().saturating_add(turn));
		}
	}
}

impl TimeLimit {
	pub(crate) const fn duration(self) -> Duration {
		match self {
			Self::Silent(duration) | Self::Whole(duration) => duration,
		}
	}

	pub(crate) const fn whole(self) -> Option<Duration> {
		match self {
			Self::Silent(_) => None,
			Self::Whole(duration) => Some(duration),
		}
	}
}

impl<'run> Stopwatch<'run> {
	pub(crate) const fn limit(&self) -> TimeLimit {
		self.limit
	}

	pub(crate) fn new(clock: &'run dyn Clock, limit: TimeLimit) -> Self {
		Self {
			active: Cell::new(0),
			clock,
			idle: IdleLimit::new(clock, limit.duration()),
			limit,
			since: Cell::new(Duration::ZERO),
			spent: Cell::new(Duration::ZERO),
		}
	}

	pub(crate) fn remaining(&self) -> Option<Duration> {
		self.limit
			.whole()
			.map(|limit| limit.saturating_sub(self.spent()))
	}

	pub(crate) fn running(&self) -> Running<'_> {
		if self.active.get() == 0 {
			self.since.set(self.clock.elapsed());
			self.idle.sign();
		}
		self.active.set(self.active.get().saturating_add(1));
		Running { watch: self }
	}

	pub(crate) fn sign(&self) {
		self.idle.sign();
	}

	pub(crate) fn silent_too_long<'call>(
		&'call self,
		work: Option<&'call WorkOfProcesses<'call>>,
	) -> LocalFuture<'call, ()> {
		if self.limit.whole().is_some() {
			return Box::pin(future::pending());
		}
		self.idle.over(work)
	}

	pub(crate) fn spent(&self) -> Duration {
		let turn = if self.active.get() == 0 {
			Duration::ZERO
		} else {
			self.clock.elapsed().saturating_sub(self.since.get())
		};
		self.spent.get().saturating_add(turn)
	}
}
