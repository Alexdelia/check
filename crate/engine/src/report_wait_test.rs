use std::cell::Cell;
use std::future::poll_fn;
use std::io::{self, ErrorKind};
use std::task::Poll;

use clock::{Clock as _, ManualClock};
use jiff::Timestamp;
use pipeline::StopSignal;
use tokio::runtime::Builder;

use crate::report_wait::ReportWait;

const LONG: usize = 50;

fn answer_after(poll_count: usize) -> impl Future<Output = io::Result<usize>> {
	let mut polled = 0_usize;
	poll_fn(move |context| {
		if polled == poll_count {
			return Poll::Ready(Ok(polled));
		}
		polled = polled.saturating_add(1);
		context.waker().wake_by_ref();
		Poll::Pending
	})
}

fn answered(asked: impl Future<Output = io::Result<usize>>) -> String {
	let answer = Builder::new_current_thread()
		.build()
		.unwrap()
		.block_on(asked);
	answer.map_or_else(|error| error.kind().to_string(), |told| told.to_string())
}

#[test]
fn building_of_a_report_is_waited_for_until_the_run_stops() {
	let clock = ManualClock::at(Timestamp::UNIX_EPOCH);
	let (switch, stop) = StopSignal::pair();
	for was_cut in [false, true] {
		let wait = ReportWait {
			clock: &clock,
			stop: &stop,
			was_cut,
		};
		assert_eq!(answered(wait.built(answer_after(LONG))), LONG.to_string());
	}
	assert!(clock.elapsed().is_zero());
	switch.stop();
	let wait = ReportWait {
		clock: &clock,
		stop: &stop,
		was_cut: true,
	};
	assert_eq!(answered(wait.built(answer_after(0))), "0");
	assert_eq!(
		answered(wait.built(answer_after(LONG))),
		ErrorKind::TimedOut.to_string()
	);
}

#[test]
fn look_that_does_not_end_is_ended_and_then_given_up() {
	let clock = ManualClock::at(Timestamp::UNIX_EPOCH);
	let (_switch, stop) = StopSignal::pair();
	for (poll_count, expected, has_ended) in [
		(0, "0".to_owned(), false),
		(1, "1".to_owned(), true),
		(LONG, ErrorKind::TimedOut.to_string(), true),
	] {
		let wait = ReportWait {
			clock: &clock,
			stop: &stop,
			was_cut: false,
		};
		let ended = Cell::new(false);
		let seen = answered(wait.seen(answer_after(poll_count), || ended.set(true)));
		assert_eq!((seen, ended.get()), (expected, has_ended), "{poll_count}");
	}
}
