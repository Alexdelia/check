use std::thread;

use futures::executor::block_on;

use crate::on_thread;

#[test]
fn work_runs_on_another_thread() {
	let caller = thread::current().id();
	let worker = block_on(on_thread(|| thread::current().id())).unwrap();
	assert_ne!(worker, caller);
}

#[test]
fn a_worker_that_panics_is_an_error() {
	let ended = block_on(on_thread(|| {
		assert!(thread::current().name().is_some(), "a worker has no name");
	}));
	assert_eq!(ended.unwrap_err().to_string(), "oneshot canceled");
}
