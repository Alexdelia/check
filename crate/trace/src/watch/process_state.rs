use std::fs;
use std::path::Path;

use listener::Notification;
use rustix::event::{Timespec, poll};

const AT_WORK_LIST: [char; 2] = ['D', 'R'];
const LONGEST_CALL: u64 = 1_000_000;
const PAUSE_LIST: [(usize, Timespec); 3] = [
	(100, pause(10_000)),
	(200, pause(1_000_000)),
	(80, pause(10_000_000)),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Underway {
	pub number: u32,
	pub thread: u32,
}

impl Underway {
	fn has_passed(self) -> bool {
		!is_at_work(self.thread)
			|| number_of_call(self.thread).is_some_and(|number| number != self.number)
	}

	pub(crate) const fn of(found: &Notification) -> Self {
		Self {
			number: found.number,
			thread: found.thread,
		}
	}
}

pub(crate) fn have_passed(awaited_list: &[Underway], has_happened: impl Fn(u32) -> bool) -> bool {
	let is_over = |one: Underway| has_happened(one.thread) || one.has_passed();
	let mut left_list: Vec<(Underway, u64)> = awaited_list
		.iter()
		.filter(|one| !is_over(**one))
		.map(|one| (*one, running_time(one.thread)))
		.collect();
	for (count, pause) in PAUSE_LIST {
		for _ in 0..count {
			if left_list.is_empty() {
				return true;
			}
			let _: Option<usize> = poll(&mut [], Some(&pause)).ok();
			left_list.retain(|(one, start)| {
				!is_over(*one) && running_time(one.thread).saturating_sub(*start) <= LONGEST_CALL
			});
		}
	}
	left_list.is_empty()
}

pub(crate) fn may_be_under_way(one: Underway) -> bool {
	is_alive(one.thread) && number_of_call(one.thread).is_none_or(|number| number == one.number)
}

pub(crate) fn is_alive(thread: u32) -> bool {
	Path::new(&format!("/proc/{thread}")).exists()
}

fn is_at_work(thread: u32) -> bool {
	state(thread).is_some_and(|found| AT_WORK_LIST.contains(&found))
}

fn number_of_call(thread: u32) -> Option<u32> {
	let text = fs::read_to_string(format!("/proc/{thread}/syscall")).ok()?;
	text.split_whitespace().next()?.parse().ok()
}

const fn pause(nanosecond: i64) -> Timespec {
	Timespec {
		tv_nsec: nanosecond,
		tv_sec: 0,
	}
}

fn running_time(thread: u32) -> u64 {
	fs::read_to_string(format!("/proc/{thread}/schedstat"))
		.ok()
		.and_then(|text| text.split_whitespace().next()?.parse().ok())
		.unwrap_or_default()
}

fn state(thread: u32) -> Option<char> {
	let text = fs::read_to_string(format!("/proc/{thread}/stat")).ok()?;
	let (_, after_name) = text.rsplit_once(')')?;
	after_name.trim_start().chars().next()
}
