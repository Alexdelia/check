use std::sync::mpsc::channel;
use std::thread;

use rustix::thread::gettid;

use crate::watch::process_state::{Underway, have_passed};

const NO_CALL: u32 = u32::MAX;

fn own_number() -> u32 {
	gettid().as_raw_nonzero().get().cast_unsigned()
}

#[test]
fn thread_that_waits_works_or_has_ended_has_passed() {
	let (sender, receiver) = channel();
	let (hold, end) = channel::<()>();
	let (stop, stopped) = channel::<()>();
	let own = sender.clone();
	let waiting = thread::spawn(move || {
		own.send(own_number()).unwrap();
		let _: Option<()> = end.recv().ok();
	});
	let working = thread::spawn(move || {
		sender.send(own_number()).unwrap();
		while stopped.try_recv().is_err() {}
	});
	let mut awaited_list: Vec<Underway> = receiver
		.iter()
		.take(2)
		.map(|thread| Underway {
			number: NO_CALL,
			thread,
		})
		.collect();
	awaited_list.push(Underway {
		number: NO_CALL,
		thread: NO_CALL,
	});
	assert!(have_passed(&awaited_list, |_| false));
	hold.send(()).unwrap();
	stop.send(()).unwrap();
	waiting.join().unwrap();
	working.join().unwrap();
	assert!(have_passed(&awaited_list, |_| false));
}
