use crate::watch::interruption::{Interruption, SignalNews};

const CHILD_ENDED: u64 = 17;
const HANG_UP: u64 = 1;
const INTERRUPT: u64 = 2;
const NO_SIGNAL_LIST: [u64; 4] = [0, 9, 65, 1 << 32];
const STOP: u64 = 19;
const TERMINATE: u64 = 15;
const TIME_LIMIT: u64 = 24;

const fn cuts(signal: u64, process: u32) -> SignalNews {
	SignalNews::CutsCalls { process, signal }
}

fn may_have_happened(news_list: &[SignalNews]) -> bool {
	let mut interruption = Interruption::default();
	for news in news_list {
		interruption.add(*news);
	}
	interruption.may_have_happened()
}

const fn spared(signal: u64, process: u32) -> SignalNews {
	SignalNews::SentToNoHandler { process, signal }
}

#[test]
fn run_without_news_was_never_interrupted() {
	assert!(!may_have_happened(&[]));
}

#[test]
fn signal_that_comes_by_itself_needs_only_the_handler() {
	assert!(may_have_happened(&[cuts(CHILD_ENDED, 1)]));
	assert!(!may_have_happened(&[SignalNews::Sent(CHILD_ENDED)]));
}

#[test]
fn signal_whose_handler_nobody_tells_needs_only_the_sender() {
	assert!(may_have_happened(&[SignalNews::Sent(INTERRUPT)]));
	assert!(may_have_happened(&[spared(INTERRUPT, 1)]));
	assert!(!may_have_happened(&[cuts(INTERRUPT, 1)]));
}

#[test]
fn signal_of_a_program_needs_both_in_any_order() {
	let sent = SignalNews::Sent(TERMINATE);
	let handler = cuts(TERMINATE, 1);
	assert!(!may_have_happened(&[handler]));
	assert!(!may_have_happened(&[sent]));
	assert!(may_have_happened(&[handler, sent]));
	assert!(may_have_happened(&[sent, handler]));
	assert!(may_have_happened(&[SignalNews::SentUnknown, handler]));
}

#[test]
fn signal_to_a_process_without_a_handler_cuts_nothing_elsewhere() {
	assert!(!may_have_happened(&[
		cuts(TERMINATE, 1),
		spared(TERMINATE, 2)
	]));
	assert!(!may_have_happened(&[
		spared(TERMINATE, 2),
		cuts(TERMINATE, 1)
	]));
}

#[test]
fn handler_made_in_the_same_moment_as_the_signal_counts() {
	assert!(may_have_happened(&[
		cuts(TERMINATE, 2),
		spared(TERMINATE, 2)
	]));
	assert!(may_have_happened(&[
		spared(TERMINATE, 2),
		cuts(TERMINATE, 2)
	]));
}

#[test]
fn stopped_process_can_be_hung_up() {
	assert!(may_have_happened(&[
		cuts(HANG_UP, 1),
		SignalNews::Sent(STOP)
	]));
}

#[test]
fn number_that_is_no_signal_changes_nothing() {
	for number in NO_SIGNAL_LIST {
		assert!(!may_have_happened(&[
			cuts(number, 1),
			SignalNews::Sent(number)
		]));
	}
}

#[test]
fn limit_of_processor_time_at_the_start_is_a_signal_to_come() {
	let mut limited = Interruption::at_the_start(true);
	let mut free = Interruption::at_the_start(false);
	limited.add(cuts(TIME_LIMIT, 1));
	free.add(cuts(TIME_LIMIT, 1));
	assert!(limited.may_have_happened());
	assert!(!free.may_have_happened());
}
