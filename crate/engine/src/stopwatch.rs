use std::cell::Cell;
use std::time::Duration;

use clock::Clock;

pub(crate) struct Stopwatch<'run> {
	active: Cell<usize>,
	clock: &'run dyn Clock,
	limit: Duration,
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

impl<'run> Stopwatch<'run> {
	pub(crate) const fn limit(&self) -> Duration {
		self.limit
	}

	pub(crate) const fn new(clock: &'run dyn Clock, limit: Duration) -> Self {
		Self {
			active: Cell::new(0),
			clock,
			limit,
			since: Cell::new(Duration::ZERO),
			spent: Cell::new(Duration::ZERO),
		}
	}

	pub(crate) fn remaining(&self) -> Duration {
		let turn = if self.active.get() == 0 {
			Duration::ZERO
		} else {
			self.clock.elapsed().saturating_sub(self.since.get())
		};
		self.limit
			.saturating_sub(self.spent.get())
			.saturating_sub(turn)
	}

	pub(crate) fn running(&self) -> Running<'_> {
		if self.active.get() == 0 {
			self.since.set(self.clock.elapsed());
		}
		self.active.set(self.active.get().saturating_add(1));
		Running { watch: self }
	}

	pub(crate) fn spent(&self) -> Duration {
		self.limit.saturating_sub(self.remaining())
	}
}
