use std::cell::Cell;
use std::future::poll_fn;
use std::task::Poll;

use clock::ManualClock;
use jiff::Timestamp;
use tokio::runtime::Builder;

use crate::patience::told_when_long;

fn asked_count(ready_after: usize, told_at: usize) -> usize {
	let clock = ManualClock::at(Timestamp::UNIX_EPOCH);
	let asked = Cell::new(0_usize);
	let polled = Cell::new(0_usize);
	let tell = || {
		asked.set(asked.get().saturating_add(1));
		asked.get() == told_at
	};
	let wait = Box::pin(poll_fn(|context| {
		polled.set(polled.get().saturating_add(1));
		if polled.get() > ready_after {
			return Poll::Ready(());
		}
		context.waker().wake_by_ref();
		Poll::Pending
	}));
	Builder::new_current_thread()
		.build()
		.unwrap()
		.block_on(told_when_long(&clock, &tell, wait));
	asked.get()
}

#[test]
fn holder_that_is_known_later_is_told_later_and_once() {
	assert_eq!(asked_count(0, 1), 0);
	assert_eq!(asked_count(9, 1), 1);
	assert_eq!(asked_count(9, 3), 3);
}
