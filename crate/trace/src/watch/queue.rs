use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use listener::{Listener, Notification};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

const MOST_PATIENT: usize = 2;

#[derive(Debug, Default)]
pub(crate) struct Queue {
	bell: Condvar,
	door: Mutex<()>,
	line: Mutex<Line>,
}

#[derive(Debug, Default)]
struct Line {
	idle_count: usize,
	is_over: bool,
	waiting_list: VecDeque<Notification>,
}

impl Queue {
	pub(crate) fn close(&self) {
		self.line().is_over = true;
		self.bell.notify_all();
	}

	pub(crate) fn is_too_long(&self) -> bool {
		let line = self.line();
		line.idle_count == 0 && line.waiting_list.len() > MOST_PATIENT
	}

	fn line(&self) -> MutexGuard<'_, Line> {
		self.line.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn next(&self) -> Option<Notification> {
		let mut line = self.line();
		let next = line.waiting_list.pop_front();
		let needs_help = line.idle_count > 0 && line.waiting_list.len() > MOST_PATIENT;
		drop(line);
		if needs_help {
			self.bell.notify_one();
		}
		next
	}

	fn take(&self, listener: &Listener) {
		while is_somebody_waiting(listener) {
			if let Ok(found) = listener.receive() {
				self.line().waiting_list.push_back(found);
			}
		}
	}

	pub(crate) fn take_all(&self, listener: &Listener) {
		let _held = self.door.lock().unwrap_or_else(PoisonError::into_inner);
		self.take(listener);
	}

	pub(crate) fn take_all_unless_somebody_does(&self, listener: &Listener) {
		if let Ok(_held) = self.door.try_lock() {
			self.take(listener);
		}
	}

	pub(crate) fn wait(&self) -> bool {
		let mut woken = self
			.bell
			.wait_while(self.with_one_more_idle(), |known| {
				!known.is_over && known.waiting_list.is_empty()
			})
			.unwrap_or_else(PoisonError::into_inner);
		woken.idle_count = woken.idle_count.saturating_sub(1);
		!woken.is_over
	}

	fn with_one_more_idle(&self) -> MutexGuard<'_, Line> {
		let mut line = self.line();
		line.idle_count = line.idle_count.saturating_add(1);
		line
	}
}

fn is_somebody_waiting(listener: &Listener) -> bool {
	let mut waited = [PollFd::new(listener, PollFlags::IN)];
	poll(&mut waited, Some(&Timespec::default())).is_ok_and(|count| count > 0)
		&& waited
			.iter()
			.any(|one| one.revents().contains(PollFlags::IN))
}
