use std::mem;

use tree::Stamp;

use crate::action::Action;
use crate::run_log::RunLog;
use crate::watch::listening::Door;
use crate::watch::process_state::is_alive;
use crate::watch::thing::stamp_at;

const FEW: usize = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Doubt {
	pub done: Vec<Action>,
	pub otherwise: Vec<Action>,
	pub sign: Sign,
}

#[derive(Debug, Default)]
pub(crate) struct DoubtList(Vec<Open>);

#[derive(Debug)]
struct Open {
	doubt: Doubt,
	line: u64,
	thread: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Sign {
	Changed { before: Stamp, path: Vec<u8> },
	Gone { before: Stamp, path: Vec<u8> },
	Linked(Vec<u8>),
	Made(Vec<u8>),
	Opened(Door),
}

impl DoubtList {
	pub(crate) fn add(&mut self, doubt: Doubt, thread: u32, line: u64) {
		self.0.push(Open {
			doubt,
			line,
			thread,
		});
	}

	fn close(&mut self, is_over: impl Fn(&Open) -> bool, run_log: &mut RunLog) {
		for open in mem::take(&mut self.0) {
			let action_list = if open.doubt.sign.is_seen() {
				open.doubt.done
			} else if is_over(&open) {
				open.doubt.otherwise
			} else {
				self.0.push(open);
				continue;
			};
			for action in action_list {
				run_log.done(action, open.line);
			}
		}
	}

	pub(crate) fn close_all(&mut self, run_log: &mut RunLog) {
		self.close(|_| true, run_log);
	}

	pub(crate) fn close_before(&mut self, thread: u32, run_log: &mut RunLog) {
		let are_many = self.0.len() > FEW;
		self.close(
			|open| open.thread == thread || (are_many && !is_alive(open.thread)),
			run_log,
		);
	}

	pub(crate) fn close_passed(&mut self, thread_list: &[u32], run_log: &mut RunLog) {
		self.close(|open| thread_list.contains(&open.thread), run_log);
	}

	pub(crate) fn has_happened(&self, thread: u32) -> bool {
		self.0
			.iter()
			.any(|open| open.thread == thread && open.doubt.sign.is_seen())
	}

	pub(crate) fn postpone(&mut self, line: u64) {
		for open in &mut self.0 {
			if !matches!(open.doubt.sign, Sign::Made(_)) {
				open.line = line;
			}
		}
	}
}

impl Sign {
	fn is_seen(&self) -> bool {
		match self {
			Self::Changed { before, path } => stamp_at(path).as_ref() != Some(before),
			Self::Gone { before, path } => {
				!stamp_at(path).is_some_and(|now| now.is_same_file(before))
			}
			Self::Linked(path) | Self::Made(path) => stamp_at(path).is_some(),
			Self::Opened(door) => !door.has_nobody_behind(),
		}
	}
}
