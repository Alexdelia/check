use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use rustix::event::Timespec;

use crate::watch::rule_desk::{AskedStart, RuleDesk};

const LONG: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 30,
};
const SHORT: Timespec = Timespec {
	tv_nsec: 5_000_000,
	tv_sec: 0,
};

fn start(process: u32) -> AskedStart {
	AskedStart {
		argument_list: Vec::new(),
		parent: 1,
		process,
	}
}

#[test]
fn rule_answers_for_each_start() {
	let desk = RuleDesk::new(Arc::new(|start| start.process == 2), LONG);
	assert_eq!(desk.answer(start(1)), Some(false));
	assert_eq!(desk.answer(start(2)), Some(true));
}

#[test]
fn rule_that_hangs_is_left_alone_and_never_asked_again() {
	let (release, held) = channel::<()>();
	let door = Mutex::new(held);
	let asked_count = Arc::new(AtomicUsize::new(0));
	let count = Arc::clone(&asked_count);
	let desk = RuleDesk::new(
		Arc::new(move |_| {
			let _before = count.fetch_add(1, Ordering::SeqCst);
			door.lock().unwrap().recv().is_ok()
		}),
		SHORT,
	);
	assert_eq!(desk.answer(start(1)), None);
	assert_eq!(desk.answer(start(2)), None);
	assert!(asked_count.load(Ordering::SeqCst) <= 1);
	drop(release);
}

#[test]
fn rule_that_panics_is_not_waited_for() {
	let desk = RuleDesk::new(Arc::new(|start| start.argument_list[7].is_empty()), LONG);
	assert_eq!(desk.answer(start(1)), None);
}
