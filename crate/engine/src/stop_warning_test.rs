use std::cell::RefCell;
use std::future::{pending, ready};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use pipeline::StopSignal;

use crate::stop_warning::warned_before_a_stop;

#[test]
fn watcher_hears_of_a_stop_before_the_signal_is_sent() {
	let (switch, stop) = StopSignal::pair();
	let told = RefCell::new(Vec::new());
	let tell = |word| told.borrow_mut().push(word);
	let running = async {
		stop.stopped().await;
		tell("signal");
	};
	let mut run = pin!(warned_before_a_stop(
		stop.stopped(),
		|| tell("warning"),
		running
	));
	let mut context = Context::from_waker(Waker::noop());
	assert_eq!(run.as_mut().poll(&mut context), Poll::Pending);
	switch.stop();
	assert_eq!(run.as_mut().poll(&mut context), Poll::Ready(()));
	assert_eq!(*told.borrow(), ["warning", "signal"]);
}

#[test]
fn nobody_is_warned_of_a_command_that_ends_by_itself() {
	let run = warned_before_a_stop(pending(), || panic!("no stop"), ready(7_i32));
	let mut context = Context::from_waker(Waker::noop());
	assert_eq!(pin!(run).poll(&mut context), Poll::Ready(7_i32));
}
