use std::time::Duration;

use capture::LocalFuture;
use clock::{Clock as _, SystemClock};
use futures::FutureExt as _;
use pipeline::{Budget as _, Grant, MachineBudget};
use tempfile::TempDir;

use crate::slot_budget::{FILL_LIMIT, SlotBudget};
use crate::slot_demand::SlotDemand;
use crate::slot_holding::SlotHolding;

const CARGO: SlotDemand = SlotDemand {
	count: 4,
	widens: true,
};
const QUICK: SlotDemand = SlotDemand {
	count: 1,
	widens: false,
};

struct Machine {
	clock: SystemClock,
	count: u32,
	folder: TempDir,
}

impl Machine {
	fn new(count: u32) -> Self {
		Self {
			clock: SystemClock::start(),
			count,
			folder: TempDir::new().unwrap(),
		}
	}

	fn other_run(&self, count: u32) -> Grant {
		let grant = MachineBudget::open(self.folder.path(), self.count)
			.acquire(count)
			.now_or_never()
			.unwrap()
			.unwrap();
		assert_eq!(grant.held(), count);
		grant
	}

	fn run(&self) -> SlotBudget {
		SlotBudget::new(self.folder.path(), self.count, &self.clock)
	}
}

fn quick_list(run: &SlotBudget, count: usize) -> LocalFuture<'_, Vec<SlotHolding>> {
	Box::pin(async move {
		let mut quick_list = Vec::new();
		for _ in 0..count {
			quick_list.push(run.acquire(QUICK).await.unwrap());
		}
		quick_list
	})
}

#[tokio::test(start_paused = true)]
async fn quarter_of_the_slots_stays_free() {
	for (count, started, widest) in [(8, 4, 6), (4, 3, 3), (3, 3, 3), (2, 2, 2), (1, 1, 1)] {
		let machine = Machine::new(count);
		let run = machine.run();
		let holding = run.acquire(CARGO).await.unwrap();
		assert_eq!(holding.held(), started, "{count}");
		assert_eq!(run.widened(&holding), widest, "{count}");
		drop(machine.other_run(count - widest));
	}
}

#[tokio::test(start_paused = true)]
async fn quarter_counts_every_check_of_the_run() {
	let machine = Machine::new(8);
	let run = machine.run();
	let quick = quick_list(&run, 1).await;
	let holding = run.acquire(CARGO).await.unwrap();
	assert_eq!(run.widened(&holding), 5);
	drop(quick);
	assert_eq!(run.widened(&holding), 6);
}

#[tokio::test(start_paused = true)]
async fn written_slot_is_a_limit() {
	for (count, held) in [(8, 4), (4, 4), (2, 2)] {
		let machine = Machine::new(count);
		let run = machine.run();
		let demand = SlotDemand {
			widens: false,
			..CARGO
		};
		let holding = run.acquire(demand).await.unwrap();
		assert_eq!(holding.held(), held);
		assert_eq!(run.widened(&holding), held);
	}
}

#[tokio::test(start_paused = true)]
async fn only_free_slots_are_taken_and_at_once() {
	let machine = Machine::new(8);
	let run = machine.run();
	let other = machine.other_run(3);
	let holding = run.acquire(CARGO).await.unwrap();
	assert_eq!(run.widened(&holding), 5);
	drop(other);
	assert_eq!(run.widened(&holding), 6);
	assert_eq!(machine.clock.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn waiting_check_of_the_run_comes_first() {
	let machine = Machine::new(4);
	let run = machine.run();
	let other = machine.other_run(2);
	let holding = run.acquire(CARGO).await.unwrap();
	assert_eq!(holding.held(), 2);
	let mut quick = run.acquire(QUICK);
	assert!((&mut quick).now_or_never().is_none());
	drop(other);
	assert_eq!(run.widened(&holding), 2);
	let quick_holding = quick.await.unwrap();
	assert_eq!(run.widened(&holding), 2);
	drop(quick_holding);
	assert_eq!(run.widened(&holding), 3);
}

#[tokio::test(start_paused = true)]
async fn cargo_check_that_starts_comes_first() {
	let machine = Machine::new(8);
	let run = machine.run();
	let other = machine.other_run(4);
	let holding = run.acquire(CARGO).await.unwrap();
	let mut second = run.acquire(CARGO);
	assert!((&mut second).now_or_never().is_none());
	drop(other);
	assert_eq!(run.widened(&holding), 4);
	assert_eq!(second.await.unwrap().held(), 4);
}

#[tokio::test(start_paused = true)]
async fn start_waits_for_quick_checks_that_end() {
	let machine = Machine::new(8);
	let run = machine.run();
	let mut quick = quick_list(&run, 7).await;
	let mut start = run.acquire(CARGO);
	assert!((&mut start).now_or_never().is_none());
	drop(quick.split_off(4));
	assert_eq!(start.await.unwrap().held(), 4);
	assert!(machine.clock.elapsed() < FILL_LIMIT);
	drop(quick);
}

#[tokio::test(start_paused = true)]
async fn start_waits_no_longer_than_its_limit() {
	let machine = Machine::new(4);
	let run = machine.run();
	let quick = quick_list(&run, 3).await;
	assert_eq!(run.acquire(CARGO).await.unwrap().held(), 1);
	assert_eq!(machine.clock.elapsed(), FILL_LIMIT);
	drop(quick);
}

#[tokio::test(start_paused = true)]
async fn start_never_waits_for_another_run() {
	let machine = Machine::new(4);
	let run = machine.run();
	let _other = machine.other_run(3);
	assert_eq!(run.acquire(CARGO).await.unwrap().held(), 1);
	assert_eq!(machine.clock.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn every_slot_goes_back() {
	let machine = Machine::new(8);
	let run = machine.run();
	for _ in 0_u8..2 {
		let holding = run.acquire(CARGO).await.unwrap();
		assert_eq!(run.widened(&holding), 6);
		drop(holding);
		drop(machine.other_run(8));
	}
}

#[tokio::test(start_paused = true)]
async fn slots_of_a_start_that_is_stopped_go_back() {
	let machine = Machine::new(4);
	let run = machine.run();
	let quick = quick_list(&run, 3).await;
	let mut start = run.acquire(CARGO);
	assert!((&mut start).now_or_never().is_none());
	drop(start);
	drop(quick);
	drop(machine.other_run(4));
	assert_eq!(run.acquire(CARGO).await.unwrap().held(), 3);
}
