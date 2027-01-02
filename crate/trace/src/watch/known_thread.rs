use std::collections::BTreeMap;

use rustix::fs::{AtFlags, CWD, StatxFlags, statx};

#[derive(Debug, Default)]
pub(crate) struct KnownThread(BTreeMap<u32, Seen>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ThreadInode(Option<u64>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Seen {
	inode: u64,
	process: u32,
}

impl KnownThread {
	pub(crate) fn keep(&mut self, thread: u32, inode: ThreadInode, process: u32) {
		if let Some(known) = inode.0 {
			let seen = Seen {
				inode: known,
				process,
			};
			let _: Option<Seen> = self.0.insert(thread, seen);
		}
	}

	pub(crate) fn process(&self, thread: u32, inode: ThreadInode) -> Option<u32> {
		self.0
			.get(&thread)
			.filter(|known| inode.0.is_none_or(|now| now == known.inode))
			.map(|known| known.process)
	}
}

impl ThreadInode {
	pub(crate) fn of(thread: u32) -> Self {
		let name = format!("/proc/{thread}");
		Self(
			statx(CWD, name, AtFlags::empty(), StatxFlags::INO)
				.ok()
				.map(|found| found.stx_ino),
		)
	}
}
