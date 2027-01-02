use std::cell::Cell;
use std::time::Duration;

use capture::LocalFuture;
use clock::Clock;

const LOOK_EVERY: Duration = Duration::from_mins(1);
const WORK_OF_A_LIVING: Duration = Duration::from_secs(1);

pub(crate) type WorkOfProcesses<'call> = dyn Fn() -> Duration + 'call;

pub(crate) struct IdleLimit<'run> {
	clock: &'run dyn Clock,
	limit: Duration,
	sign_at: Cell<Duration>,
}

impl<'run> IdleLimit<'run> {
	pub(crate) fn is_over(&self) -> bool {
		self.clock.elapsed() >= self.over_at()
	}

	pub(crate) fn new(clock: &'run dyn Clock, limit: Duration) -> Self {
		Self {
			clock,
			limit,
			sign_at: Cell::new(clock.elapsed()),
		}
	}

	pub(crate) fn over<'call>(
		&'call self,
		work: Option<&'call WorkOfProcesses<'call>>,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let mut known = Duration::ZERO;
			while !self.is_over() {
				let Some(work_of_now) = work else {
					self.clock.sleep_until(self.over_at()).await;
					continue;
				};
				let look_at = self.clock.elapsed().saturating_add(LOOK_EVERY);
				self.clock.sleep_until(look_at.min(self.over_at())).await;
				let done = work_of_now();
				if done.saturating_sub(known) >= WORK_OF_A_LIVING {
					self.sign();
				}
				known = done;
			}
		})
	}

	const fn over_at(&self) -> Duration {
		self.sign_at.get().saturating_add(self.limit)
	}

	pub(crate) fn sign(&self) {
		self.sign_at.set(self.clock.elapsed());
	}
}
