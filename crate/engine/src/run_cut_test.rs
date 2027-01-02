use std::cell::Cell;
use std::future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use capture::LocalFuture;
use clock::ManualClock;
use jiff::Timestamp;

use crate::run_cut::{CutReason, CutRule, Interruption, RunCut};

const FIVE: CutRule = CutRule {
	after_failure: Some(Duration::from_secs(5)),
	limit: None,
};

#[derive(Default)]
struct Hand(Cell<bool>);

impl Interruption for Hand {
	fn interrupted(&self) -> LocalFuture<'_, ()> {
		Box::pin(future::poll_fn(|_| {
			if self.0.get() {
				Poll::Ready(())
			} else {
				Poll::Pending
			}
		}))
	}

	fn is_interrupted(&self) -> bool {
		self.0.get()
	}
}

fn clock() -> ManualClock {
	ManualClock::at(Timestamp::UNIX_EPOCH)
}

fn is_ready(future: &mut LocalFuture<'_, ()>) -> bool {
	Pin::new(future)
		.poll(&mut Context::from_waker(Waker::noop()))
		.is_ready()
}

#[test]
fn run_without_a_failure_is_never_cut() {
	let (clock, hand) = (clock(), Hand::default());
	let cut = RunCut::new(&hand, &clock, FIVE, Duration::ZERO);
	clock.advance(Duration::from_hours(9));

	assert_eq!(cut.reason(), None);
	assert!(!is_ready(&mut cut.due()));
}

#[test]
fn first_new_failure_rings_after_its_wait_and_a_later_one_moves_nothing() {
	let (clock, hand) = (clock(), Hand::default());
	let cut = RunCut::new(&hand, &clock, FIVE, Duration::ZERO);
	let mut due = cut.due();
	assert!(!is_ready(&mut due));
	cut.failed(false);
	clock.advance(Duration::from_secs(9));
	assert_eq!(cut.reason(), None, "a failure told before starts nothing");
	cut.failed(true);
	clock.advance(Duration::from_millis(4_900));
	cut.failed(true);
	assert!(!is_ready(&mut due));
	clock.advance(Duration::from_millis(100));

	assert!(is_ready(&mut due));
	assert_eq!(cut.reason(), Some(CutReason::FirstFailure));
}

#[test]
fn fail_fast_rings_at_once_and_for_a_failure_told_before() {
	let (clock, hand) = (clock(), Hand::default());
	let rule = CutRule {
		after_failure: Some(Duration::ZERO),
		limit: None,
	};
	let cut = RunCut::new(&hand, &clock, rule, Duration::ZERO);
	assert!(!cut.is_due());
	cut.failed(false);

	assert!(cut.is_due());
}

#[test]
fn limit_counts_what_was_spent_before_and_leaves_time_to_end() {
	let (clock, hand) = (clock(), Hand::default());
	let rule = CutRule {
		after_failure: None,
		limit: Some(Duration::from_secs(100)),
	};
	clock.advance(Duration::from_secs(1));
	let cut = RunCut::new(&hand, &clock, rule, Duration::from_secs(8));
	let mut due = cut.due();
	cut.failed(true);
	clock.advance(Duration::from_millis(89_999));
	assert!(!is_ready(&mut due));
	clock.advance(Duration::from_millis(1));

	assert!(is_ready(&mut due));
	assert_eq!(cut.reason(), Some(CutReason::TimeLimit));
}

#[test]
fn earlier_ring_names_the_reason_and_it_stays() {
	let (clock, hand) = (clock(), Hand::default());
	let rule = CutRule {
		limit: Some(Duration::from_secs(9)),
		..FIVE
	};
	let cut = RunCut::new(&hand, &clock, rule, Duration::ZERO);
	cut.failed(true);
	clock.advance(Duration::from_secs(20));
	assert_eq!(cut.reason(), Some(CutReason::FirstFailure));
	hand.0.set(true);

	assert_eq!(cut.reason(), Some(CutReason::FirstFailure));
}

#[test]
fn interrupt_cuts_at_once() {
	let (clock, hand) = (clock(), Hand::default());
	let cut = RunCut::new(&hand, &clock, CutRule::default(), Duration::ZERO);
	let mut due = cut.due();
	assert!(!is_ready(&mut due));
	hand.0.set(true);

	assert!(is_ready(&mut due));
	assert_eq!(cut.reason(), Some(CutReason::Interrupt));
}
