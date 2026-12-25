use std::cell::Cell;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use capture::LocalFuture;
use clock::Clock;
use futures::FutureExt as _;
use pipeline::{Budget as _, Grant, MachineBudget};
use tokio::sync::Semaphore;

use crate::slot_demand::SlotDemand;
use crate::slot_holding::SlotHolding;

pub(crate) const FILL_LIMIT: Duration = Duration::from_secs(3);
const PART_COUNT: u32 = 4;

pub(crate) struct SlotBudget {
	budget: MachineBudget,
	clock: Arc<dyn Clock>,
	count: u32,
	filling: Semaphore,
	held: Rc<Cell<u32>>,
	queue: Semaphore,
}

impl SlotBudget {
	pub(crate) fn acquire(&self, demand: SlotDemand) -> LocalFuture<'_, io::Result<SlotHolding>> {
		Box::pin(async move {
			let limit = if demand.widens {
				self.widest()
			} else {
				self.count
			};
			let wanted = demand.count.min(limit);
			let holding = SlotHolding::new(&self.held, demand.widens);
			if wanted <= 1 {
				holding.add(self.next().await?);
				return Ok(holding);
			}
			let _filling = self.filling.acquire().await;
			holding.add(self.next().await?);
			self.fill(&holding, wanted).await;
			Ok(holding)
		})
	}

	fn fill<'call>(
		&'call self,
		holding: &'call SlotHolding,
		wanted: u32,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let deadline = self.clock.elapsed().saturating_add(FILL_LIMIT);
			while holding.held() < wanted {
				if let Some(grant) = self.free_now() {
					holding.add(grant);
					continue;
				}
				if self.held.get() == holding.held() {
					return;
				}
				tokio::select! {
					biased;
					taken = self.next() => match taken {
						Ok(grant) => holding.add(grant),
						Err(_) => return,
					},
					() = self.clock.sleep_until(deadline) => return,
				}
			}
		})
	}

	fn free_now(&self) -> Option<Grant> {
		self.next().now_or_never()?.ok()
	}

	pub(crate) fn new(folder: &Path, count: u32, clock: &dyn Clock) -> Self {
		Self {
			budget: MachineBudget::open_with_clock(folder, count, clock.detached()),
			clock: clock.detached(),
			count,
			filling: Semaphore::new(1),
			held: Rc::default(),
			queue: Semaphore::new(1),
		}
	}

	fn next(&self) -> LocalFuture<'_, io::Result<Grant>> {
		Box::pin(async move {
			let _turn = self.queue.acquire().await;
			self.budget.acquire(1).await
		})
	}

	pub(crate) fn widened(&self, holding: &SlotHolding) -> u32 {
		if holding.widens()
			&& let Ok(_filling) = self.filling.try_acquire()
		{
			while self.held.get() < self.widest() {
				let Some(grant) = self.free_now() else {
					break;
				};
				holding.add(grant);
			}
		}
		holding.held()
	}

	const fn widest(&self) -> u32 {
		self.count.saturating_sub(self.count.div_euclid(PART_COUNT))
	}
}
