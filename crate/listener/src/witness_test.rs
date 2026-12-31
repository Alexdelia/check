use std::env::consts::ARCH;
use std::io::{Read as _, pipe};
use std::os::fd::AsFd as _;
use std::sync::mpsc::channel;
use std::thread;

use libc::SYS_seccomp;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::getpid;
use rustix::thread::set_no_new_privs;

use crate::filter::{Condition, MARK, Machine, Rule};
use crate::listener::Listener;
use crate::witness::{leave_behind, mark_the_end};

fn machine() -> Machine {
	Machine {
		architecture: match ARCH {
			"aarch64" => 0xc000_00b7,
			"x86_64" => 0xc000_003e,
			other => panic!("no tracer on {other}"),
		},
		foreign_from: 0x4000_0000,
		rule_list: vec![Rule {
			condition: Condition::Always,
			number: u32::try_from(SYS_seccomp).unwrap(),
		}],
	}
}

#[test]
fn witness_marks_the_end_and_keeps_nothing_else_open() {
	let (mut other_reader, other_writer) = pipe().unwrap();
	let (mut reader, writer) = pipe().unwrap();
	let (sender, receiver) = channel();
	thread::spawn(move || {
		set_no_new_privs(true).unwrap();
		sender
			.send(Listener::install(&[machine()]).unwrap())
			.unwrap();
		leave_behind(writer.as_fd(), mark_the_end).unwrap();
		drop(writer);
	})
	.join()
	.unwrap();
	drop(other_writer);
	assert_eq!(other_reader.read(&mut [0]).unwrap(), 0);
	let listener = receiver.recv().unwrap();
	let found = listener.receive().unwrap();
	assert_eq!(i64::from(found.number), SYS_seccomp);
	assert_eq!(found.argument_list[0], u64::from(MARK));
	let own = getpid().as_raw_nonzero().get().cast_unsigned();
	assert_ne!(found.thread, own);
	let mut waited = [PollFd::new(&reader, PollFlags::empty())];
	assert_eq!(poll(&mut waited, Some(&Timespec::default())).unwrap(), 0);
	listener.go_on(found.id).unwrap();
	assert_eq!(reader.read(&mut [0]).unwrap(), 0);
}
