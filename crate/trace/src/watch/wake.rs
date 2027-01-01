use std::os::fd::BorrowedFd;

use listener::Listener;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

const AFTER_THE_COMMAND: Timespec = Timespec {
	tv_nsec: 10_000_000,
	tv_sec: 0,
};
const DURING_THE_COMMAND: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 1,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Wake {
	Asked,
	Ended,
	Nothing,
	Over,
	Stopped,
}

impl Wake {
	pub(crate) fn next(
		listener: &Listener,
		stop: BorrowedFd<'_>,
		awaited: Option<&PollFd<'_>>,
	) -> Self {
		let mut waited = vec![
			PollFd::new(listener, PollFlags::IN),
			PollFd::from_borrowed_fd(stop, PollFlags::IN),
		];
		waited.extend(awaited.cloned());
		let patience = if awaited.is_some() {
			DURING_THE_COMMAND
		} else {
			AFTER_THE_COMMAND
		};
		match poll(&mut waited, Some(&patience)) {
			Ok(0) | Err(Errno::INTR) => return Self::Nothing,
			Ok(_) => {}
			Err(_) => return Self::Stopped,
		}
		let told = |at: usize| waited.get(at).map_or(PollFlags::empty(), PollFd::revents);
		if !told(1).is_empty() {
			Self::Stopped
		} else if !told(2).is_empty() {
			Self::Ended
		} else if told(0).contains(PollFlags::IN) {
			Self::Asked
		} else if told(0).is_empty() {
			Self::Nothing
		} else {
			Self::Over
		}
	}
}
