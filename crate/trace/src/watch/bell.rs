use std::io;
use std::mem;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::{Mutex, MutexGuard, PoisonError};

use rustix::event::{EventfdFlags, eventfd};
use rustix::io::{read, write};

const ONCE: [u8; 8] = 1_u64.to_le_bytes();

#[derive(Debug)]
pub(crate) struct Bell {
	descriptor: OwnedFd,
	unit_list: Mutex<Vec<u64>>,
}

impl Bell {
	fn asked(&self) -> MutexGuard<'_, Vec<u64>> {
		self.unit_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn heard(&self) -> Vec<u64> {
		let mut count = [0; 8];
		let _: Option<usize> = read(&self.descriptor, &mut count).ok();
		mem::take(&mut *self.asked())
	}

	pub(crate) fn new() -> io::Result<Self> {
		Ok(Self {
			descriptor: eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?,
			unit_list: Mutex::new(Vec::new()),
		})
	}

	pub(crate) fn ring(&self) {
		let _: Option<usize> = write(&self.descriptor, &ONCE).ok();
	}

	pub(crate) fn ring_for(&self, unit: u64) {
		self.asked().push(unit);
		self.ring();
	}
}

impl AsFd for Bell {
	fn as_fd(&self) -> BorrowedFd<'_> {
		self.descriptor.as_fd()
	}
}
