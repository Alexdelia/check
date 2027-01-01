use std::ffi::OsStr;
use std::fs;
use std::process;

use rustix::event::{Timespec, poll};
use rustix::process::{Pid, WaitOptions, waitpid};

use crate::watch::session_set::SessionSet;
use crate::watch::thread_status::filter_count;

const ENDED_LIST: [&str; 3] = ["X", "Z", "x"];
const MOST_LOOKS: usize = 200;
const PAUSE: Timespec = Timespec {
	tv_nsec: 1_000_000,
	tv_sec: 0,
};

#[derive(Debug)]
pub(crate) struct Household {
	command: u32,
	filter_count: u32,
	session_set: SessionSet,
	witness: Option<u32>,
}

#[derive(Debug)]
struct Member {
	has_ended: bool,
	number: u32,
}

impl Household {
	pub(crate) fn add_session(&self, session: u32) {
		self.session_set.add(session);
	}

	fn child_list(&self) -> Vec<Member> {
		let own = process::id();
		fs::read_to_string(format!("/proc/{own}/task/{own}/children"))
			.unwrap_or_default()
			.split_whitespace()
			.filter_map(|child| self.member(child.parse().ok()?))
			.collect()
	}

	pub(crate) const fn know_witness(&mut self, process: u32) {
		self.witness = Some(process);
	}

	pub(crate) fn left_list(&self) -> Vec<u32> {
		let Ok(entry_list) = fs::read_dir("/proc") else {
			return Vec::new();
		};
		let mut left_list: Vec<u32> = entry_list
			.filter_map(|entry| number(&entry.ok()?.file_name()))
			.filter_map(|process| self.member(process))
			.filter(|member| !member.has_ended)
			.map(|member| member.number)
			.collect();
		left_list.sort_unstable();
		left_list
	}

	fn member(&self, process: u32) -> Option<Member> {
		let text = fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
		let (_, after_name) = text.rsplit_once(')')?;
		let mut word_list = after_name.split_whitespace();
		let state = word_list.next()?;
		let session = word_list.nth(2)?.parse().ok()?;
		let is_ours = Some(process) != self.witness
			&& process != self.command
			&& self.session_set.contains(session)
			&& filter_count(process) > self.filter_count;
		is_ours.then(|| Member {
			has_ended: ENDED_LIST.contains(&state),
			number: process,
		})
	}

	pub(crate) fn new(command: u32, session_set: SessionSet) -> Self {
		session_set.add(command);
		Self {
			command,
			filter_count: filter_count(process::id()),
			session_set,
			witness: None,
		}
	}

	pub(crate) fn part_with_witness(&mut self) {
		let witness = self
			.witness
			.take()
			.and_then(|process| Pid::from_raw(process.cast_signed()));
		if witness.is_some() {
			let _: Option<_> = waitpid(witness, WaitOptions::empty()).ok();
		}
	}

	pub(crate) fn reap(&self) {
		for member in self.child_list().iter().filter(|member| member.has_ended) {
			let ended = Pid::from_raw(member.number.cast_signed());
			if ended.is_some() {
				let _: Option<_> = waitpid(ended, WaitOptions::NOHANG).ok();
			}
		}
	}

	pub(crate) fn reap_last(&self) {
		for _ in 0..MOST_LOOKS {
			self.reap();
			if self.child_list().is_empty() {
				return;
			}
			let _: Option<usize> = poll(&mut [], Some(&PAUSE)).ok();
		}
	}
}

fn number(name: &OsStr) -> Option<u32> {
	name.to_str()?.parse().ok()
}
