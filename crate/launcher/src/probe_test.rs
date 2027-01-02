use std::thread;

use rustix::thread::no_new_privs;

use crate::extent::Extent;
use crate::filtered::filtered;
use crate::probe::{probe, refused_scope};
use crate::reason::Reason;

#[test]
fn this_machine_can_trace_and_the_probe_leaves_nothing_behind() {
	assert_eq!(probe(), Ok(()));
	assert!(!no_new_privs().unwrap());
	assert_eq!(probe(), Ok(()));
}

#[test]
fn process_under_a_listener_says_so() {
	let answer = thread::spawn(|| {
		let listener = filtered(Extent::Usual).unwrap();
		let served = thread::spawn(move || {
			while let Ok(found) = listener.receive() {
				listener.go_on(found.id).unwrap();
			}
		});
		(probe(), served)
	});
	let (found, served) = answer.join().unwrap();
	assert_eq!(found, Err(Reason::AlreadyTraced));
	drop(served);
}

#[test]
fn only_a_scope_that_lets_a_parent_read_is_enough() {
	assert_eq!(refused_scope("", false), None);
	assert_eq!(refused_scope("0\n", false), None);
	assert_eq!(refused_scope("1\n", false), None);
	assert_eq!(refused_scope("2\n", false), Some(Reason::PtraceScope(2)));
	assert_eq!(refused_scope("2\n", true), None);
	assert_eq!(refused_scope("3\n", true), Some(Reason::PtraceScope(3)));
}
