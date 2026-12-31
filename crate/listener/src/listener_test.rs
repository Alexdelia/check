use std::env::consts::ARCH;
use std::io;
use std::sync::mpsc;
use std::thread;

use libc::{ENOENT, ENOSYS, SYS_getsid};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;
use rustix::process::getsid;
use rustix::thread::{gettid, set_no_new_privs};

use crate::filter::{Condition, Machine, Rule};
use crate::listener::Listener;

fn architecture() -> u32 {
	match ARCH {
		"aarch64" => 0xc000_00b7,
		"x86_64" => 0xc000_003e,
		other => panic!("no tracer on {other}"),
	}
}

fn own_session() -> Result<i32, i32> {
	getsid(None)
		.map(|session| session.as_raw_nonzero().get())
		.map_err(Errno::raw_os_error)
}

fn machine() -> Machine {
	Machine {
		architecture: architecture(),
		foreign_from: 0x4000_0000,
		rule_list: vec![Rule {
			condition: Condition::Always,
			number: u32::try_from(SYS_getsid).unwrap(),
		}],
	}
}

fn traced_thread<Answer>(answer: Answer) -> (u32, Result<i32, i32>)
where
	Answer: FnOnce(&Listener) -> u32,
{
	let (sender, receiver) = mpsc::channel();
	let asker = thread::spawn(move || {
		set_no_new_privs(true).unwrap();
		sender
			.send((Listener::install(&[machine()]).unwrap(), gettid()))
			.unwrap();
		own_session()
	});
	let (listener, thread) = receiver.recv().unwrap();
	let told = answer(&listener);
	assert_eq!(told, thread.as_raw_nonzero().get().cast_unsigned());
	let session = asker.join().unwrap();
	let mut ready = [PollFd::new(&listener, PollFlags::IN)];
	let _: usize = poll(&mut ready, None).unwrap();
	(ready[0].revents().bits().into(), session)
}

#[test]
fn call_goes_on_and_the_end_of_the_last_thread_is_told() {
	let expected = own_session();
	let (flags, session) = traced_thread(|listener| {
		drop(listener.wake_on_the_same_processor(true));
		drop(listener.wake_on_the_same_processor(false));
		let found = listener.receive().unwrap();
		assert_eq!(found.architecture, architecture());
		assert_eq!(i64::from(found.number), SYS_getsid);
		listener.go_on(found.id).unwrap();
		found.thread
	});
	assert_eq!(session, expected);
	assert_eq!(flags, u32::from(PollFlags::HUP.bits()));
}

#[test]
fn refused_call_fails_and_an_unknown_answer_does_not_count() {
	let (_, session) = traced_thread(|listener| {
		let found = listener.receive().unwrap();
		let unknown = listener.go_on(found.id.wrapping_add(1)).unwrap_err();
		assert_eq!(unknown.raw_os_error(), Some(ENOENT));
		listener.refuse(found.id).unwrap();
		found.thread
	});
	assert_eq!(session, Err(ENOSYS));
}

#[test]
fn second_listener_is_refused() {
	let error = thread::spawn(|| {
		set_no_new_privs(true).unwrap();
		let _first = Listener::install(&[machine()]).unwrap();
		Listener::install(&[machine()]).unwrap_err()
	})
	.join()
	.unwrap();
	assert_eq!(error.raw_os_error(), Some(libc::EBUSY));
}

#[test]
fn listener_needs_the_promise_of_no_new_privileges_or_the_right() {
	let answer = thread::spawn(|| Listener::install(&[machine()]).map(drop))
		.join()
		.unwrap();
	let is_allowed = answer.is_ok();
	let is_refused = answer.is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied);
	assert!(is_allowed || is_refused);
}
