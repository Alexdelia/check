use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fs;

use launcher::ProcessRow;
use proc::Leftover;

const HELPER_LIST: [&[u8]; 3] = [
	b"from multiprocessing.forkserver import main",
	b"from multiprocessing.resource_tracker import main",
	b"from multiprocessing.semaphore_tracker import main",
];

#[derive(Debug, Default)]
pub(crate) struct BriefHelper {
	known_set: RefCell<BTreeSet<u32>>,
	leader: Cell<Option<u32>>,
}

impl BriefHelper {
	pub(crate) fn follow(&self, leader: u32) {
		self.leader.set(Some(leader));
	}

	pub(crate) fn look(&self) {
		let Some(leader) = self.leader.get() else {
			return;
		};
		let found_list = ProcessRow::left_by(leader)
			.into_iter()
			.map(|row| row.number)
			.filter(|process| is_helper(*process));
		self.known_set.borrow_mut().extend(found_list);
	}

	pub(crate) fn without(&self, leftover_list: Vec<Leftover>) -> Vec<Leftover> {
		let known_set = self.known_set.borrow();
		leftover_list
			.into_iter()
			.filter(|leftover| !known_set.contains(&leftover.pid))
			.collect()
	}
}

fn is_helper(process: u32) -> bool {
	fs::read(format!("/proc/{process}/cmdline")).is_ok_and(|text| names_helper(&text))
}

pub(crate) fn names_helper(text: &[u8]) -> bool {
	text.split(|byte| *byte == 0)
		.any(|word| HELPER_LIST.iter().any(|start| word.starts_with(start)))
}
