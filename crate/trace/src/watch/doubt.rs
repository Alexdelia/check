use std::mem;

use tree::Stamp;

use crate::action::Action;
use crate::socket_key::SocketKey;
use crate::watch::listening::Door;
use crate::watch::part_arena::PartId;
use crate::watch::process_state::{Underway, is_alive, may_be_under_way};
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
	call: Underway,
	doubt: Doubt,
	line: u64,
	part_list: Vec<PartId>,
}

#[derive(Debug)]
pub(crate) struct Settled {
	pub action_list: Vec<Action>,
	pub line: u64,
	pub part_list: Vec<PartId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Sign {
	Bound(Vec<u8>),
	Changed { before: Stamp, path: Vec<u8> },
	Gone { before: Stamp, path: Vec<u8> },
	Linked(Vec<u8>),
	Made(Vec<u8>),
	Opened(Door),
}

impl Doubt {
	fn settled(&self, is_last_look: bool) -> Option<Vec<Action>> {
		if let Sign::Opened(door) = &self.sign {
			return is_last_look.then(|| {
				let mut action_list = door.action_list(&door.behind());
				action_list.extend(self.otherwise.iter().cloned());
				action_list
			});
		}
		if !self.sign.is_seen() {
			return is_last_look.then(|| self.otherwise.clone());
		}
		let mut action_list = self.done.clone();
		if let Sign::Bound(path) = &self.sign {
			let made = stamp_at(path);
			action_list.extend(made.map(|stamp| Action::own(SocketKey::of_file(&stamp))));
		}
		Some(action_list)
	}
}

impl DoubtList {
	pub(crate) fn add(&mut self, doubt: Doubt, call: Underway, line: u64) {
		self.0.push(Open {
			call,
			doubt,
			line,
			part_list: Vec::new(),
		});
	}

	fn close(&mut self, is_over: impl Fn(&Open) -> bool) -> Vec<Settled> {
		let mut settled_list = Vec::new();
		for open in mem::take(&mut self.0) {
			let is_last_look = is_over(&open);
			match open.doubt.settled(is_last_look) {
				Some(action_list) => settled_list.push(Settled {
					action_list,
					line: open.line,
					part_list: open.part_list,
				}),
				None => self.0.push(open),
			}
		}
		settled_list
	}

	pub(crate) fn close_all(&mut self) -> Vec<Settled> {
		self.close(|_| true)
	}

	pub(crate) fn close_before(&mut self, thread: u32) -> Vec<Settled> {
		let are_many = self.0.len() > FEW;
		self.close(|open| open.call.thread == thread || (are_many && !is_alive(open.call.thread)))
	}

	pub(crate) fn close_passed(&mut self, thread_list: &[u32]) -> Vec<Settled> {
		self.close(|open| thread_list.contains(&open.call.thread))
	}

	pub(crate) fn count_for(&mut self, thread_list: &[u32], part_list: &[PartId]) {
		for open in &mut self.0 {
			if thread_list.contains(&open.call.thread) {
				open.part_list.extend(part_list);
			}
		}
	}

	pub(crate) fn has_happened(&self, thread: u32) -> bool {
		self.0
			.iter()
			.any(|open| open.call.thread == thread && open.doubt.sign.is_seen())
	}

	pub(crate) fn holds(&self, thread: u32) -> bool {
		self.0.iter().any(|open| open.call.thread == thread)
	}

	pub(crate) fn over_list(&self) -> Vec<u32> {
		self.0
			.iter()
			.filter(|open| !may_be_under_way(open.call))
			.map(|open| open.call.thread)
			.collect()
	}

	pub(crate) fn postpone(&mut self, line: u64) {
		for open in &mut self.0 {
			if !matches!(open.doubt.sign, Sign::Bound(_) | Sign::Made(_)) {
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
			Self::Bound(path) | Self::Linked(path) | Self::Made(path) => stamp_at(path).is_some(),
			Self::Opened(_) => false,
		}
	}
}
