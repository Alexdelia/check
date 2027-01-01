use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use launcher::{Guest, KnownSession};
use listener::Listener;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{WaitOptions, waitpid};

use crate::watch::bell::Bell;

const MOST_LOOKS: usize = 200;
const PATIENCE: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 1,
};
const PAUSE: Timespec = Timespec {
	tv_nsec: 1_000_000,
	tv_sec: 0,
};

#[derive(Debug)]
pub(crate) struct GuardPost {
	arrival: Bell,
	guard: Mutex<Option<Guest>>,
	is_called: AtomicBool,
}

impl GuardPost {
	pub(crate) fn calls_for_guard(&self) -> bool {
		!self.is_called.swap(true, Ordering::Relaxed)
	}

	pub(crate) fn dismiss(&self) {
		let Some(guard) = self.guard().take() else {
			return;
		};
		let process = guard.process().ok();
		drop(guard);
		for _ in 0..MOST_LOOKS {
			if process.is_none()
				|| waitpid(process, WaitOptions::NOHANG).map_or(true, |end| end.is_some())
			{
				return;
			}
			let _: Option<usize> = poll(&mut [], Some(&PAUSE)).ok();
		}
	}

	pub(crate) fn entrust(&self, listener: &Listener) {
		let mut waited = [PollFd::new(&self.arrival, PollFlags::IN)];
		if poll(&mut waited, Some(&PATIENCE)) == Ok(0) {
			self.arrival.ring();
		}
		self.tell(|guard| guard.entrust(listener));
	}

	fn guard(&self) -> MutexGuard<'_, Option<Guest>> {
		self.guard.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn new() -> io::Result<Self> {
		Ok(Self {
			arrival: Bell::new()?,
			guard: Mutex::new(None),
			is_called: AtomicBool::new(false),
		})
	}

	pub(crate) fn take(&self, guard: Guest) {
		*self.guard() = Some(guard);
		self.arrival.ring();
	}

	fn tell(&self, message: impl FnOnce(&Guest) -> io::Result<()>) {
		if let Some(guard) = self.guard().as_ref() {
			let _: Option<()> = message(guard).ok();
		}
	}

	pub(crate) fn tell_session(&self, session: KnownSession) {
		self.tell(|guard| guard.tell_session(session));
	}
}
