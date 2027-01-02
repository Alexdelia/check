use std::cell::Cell;
use std::pin::Pin;
use std::task::{Context, Waker};
use std::time::Duration;

use clock::ManualClock;
use jiff::Timestamp;

use crate::idle_limit::{IdleLimit, WorkOfProcesses};

const NINE: Duration = Duration::from_mins(9);

fn second_until_over(work: Option<&WorkOfProcesses<'_>>, sign_at: &[u64], end: u64) -> Option<u64> {
	let clock = ManualClock::at(Timestamp::UNIX_EPOCH);
	let limit = IdleLimit::new(&clock, NINE);
	let mut over = limit.over(work);
	for second in 1..=end {
		clock.advance(Duration::from_secs(1));
		if sign_at.contains(&second) {
			limit.sign();
		}
		let is_over = Pin::new(&mut over)
			.poll(&mut Context::from_waker(Waker::noop()))
			.is_ready();
		if is_over {
			return Some(second);
		}
	}
	None
}

#[test]
fn silence_is_over_after_the_limit_and_each_sign_starts_it_again() {
	assert_eq!(second_until_over(None, &[], 700), Some(540));
	assert_eq!(second_until_over(None, &[100, 500], 2000), Some(1040));
}

#[test]
fn silent_build_that_works_is_not_over() {
	let spent = Cell::new(0);
	let works = || {
		spent.set(spent.get() + 1);
		Duration::from_secs(spent.get())
	};
	let sleeps = || Duration::from_millis(900);

	assert_eq!(second_until_over(Some(&works), &[], 700), None);
	assert_eq!(second_until_over(Some(&sleeps), &[], 700), Some(540));
}
