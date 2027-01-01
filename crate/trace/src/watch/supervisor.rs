use std::collections::BTreeMap;
use std::io;
use std::os::fd::AsFd as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, Builder, JoinHandle, Scope};

use launcher::{Guest, Meeting, Order};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{getpid, set_child_subreaper};

use crate::watch::bell::Bell;
use crate::watch::supervised::Supervised;
use crate::watch::visit::{Tidings, Visit};

const MOST_FAILURES: usize = 100;
const NOW: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 0,
};
const PATIENCE: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 1,
};
const PAUSE: Timespec = Timespec {
	tv_nsec: 10_000_000,
	tv_sec: 0,
};

type SenderMap = BTreeMap<u64, Sender<Tidings>>;

#[derive(Debug)]
pub struct Supervisor {
	folder: PathBuf,
	next_unit: AtomicU64,
	room: Arc<Room>,
	thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct Room {
	bell: Arc<Bell>,
	meeting: Meeting,
	sender_map: Mutex<SenderMap>,
	stop: Bell,
}

impl Supervisor {
	#[must_use]
	pub fn expect(&self, takes_terminal: bool) -> Supervised {
		let unit = self.next_unit.fetch_add(1, Ordering::Relaxed);
		let (sender, receiver) = channel();
		drop(self.room.expected().insert(unit, sender));
		let order = Order {
			folder: Some(&self.folder),
			takes_terminal,
			unit,
		};
		Supervised::new(
			Arc::clone(&self.room.bell),
			receiver,
			unit,
			order.word_list(),
		)
	}

	pub fn open(folder: &Path) -> io::Result<Self> {
		set_child_subreaper(Some(getpid()))?;
		let room = Arc::new(Room {
			bell: Arc::new(Bell::new()?),
			meeting: Meeting::open(folder)?,
			sender_map: Mutex::new(SenderMap::new()),
			stop: Bell::new()?,
		});
		let shared = Arc::clone(&room);
		let thread = Builder::new()
			.name("supervisor".to_owned())
			.spawn(move || thread::scope(|scope| shared.receive_all(scope)))?;
		Ok(Self {
			folder: folder.to_path_buf(),
			next_unit: AtomicU64::new(0),
			room,
			thread: Some(thread),
		})
	}
}

impl Drop for Supervisor {
	fn drop(&mut self) {
		self.room.stop.ring();
		let _: Option<()> = self.thread.take().and_then(|known| known.join().ok());
	}
}

impl Room {
	fn expected(&self) -> MutexGuard<'_, SenderMap> {
		self.sender_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
	}

	fn forget_who_never_came(&self) {
		let unit_list = self.bell.heard();
		if unit_list.is_empty() {
			return;
		}
		let mut expected = self.expected();
		for unit in unit_list {
			drop(expected.remove(&unit));
		}
	}

	fn is_guest_waiting(&self) -> bool {
		let mut waited = [PollFd::new(&self.meeting, PollFlags::IN)];
		poll(&mut waited, Some(&NOW)).is_ok_and(|count| count > 0)
	}

	fn receive<'scope, 'room>(&'room self, scope: &'scope Scope<'scope, 'room>) -> bool {
		let Ok(guest) = self.meeting.guest() else {
			let mut stop = [PollFd::new(&self.stop, PollFlags::IN)];
			let _: Option<usize> = poll(&mut stop, Some(&PAUSE)).ok();
			return false;
		};
		if let Some(visit) = self.visit(guest) {
			let _: Option<()> = Builder::new()
				.name("watcher".to_owned())
				.spawn_scoped(scope, move || visit.run())
				.ok()
				.map(drop);
		}
		true
	}

	fn receive_all<'scope, 'room>(&'room self, scope: &'scope Scope<'scope, 'room>) {
		let mut failure_count = 0;
		loop {
			let mut waited = [
				PollFd::new(&self.meeting, PollFlags::IN),
				PollFd::new(&*self.bell, PollFlags::IN),
				PollFd::new(&self.stop, PollFlags::IN),
			];
			let _: Option<usize> = poll(&mut waited, None).ok();
			let [_, bell, stop] = waited.map(|one| !one.revents().is_empty());
			if stop {
				self.expected().clear();
				return;
			}
			failure_count = self.receive_waiting(scope, failure_count);
			if bell {
				self.forget_who_never_came();
			}
		}
	}

	fn receive_waiting<'scope, 'room>(
		&'room self,
		scope: &'scope Scope<'scope, 'room>,
		failure_count: usize,
	) -> usize {
		let mut left = failure_count;
		while self.is_guest_waiting() {
			if self.receive(scope) {
				left = 0;
			} else if left < MOST_FAILURES {
				return left.saturating_add(1);
			} else {
				drop(self.meeting.turn_away());
				return 0;
			}
		}
		0
	}

	fn visit(&self, guest: Guest) -> Option<Visit<'_>> {
		let mut waited = [PollFd::new(&guest, PollFlags::IN)];
		let has_spoken = poll(&mut waited, Some(&PATIENCE)).is_ok_and(|count| count > 0);
		let hello = has_spoken.then(|| guest.hello().ok()).flatten()?;
		let process = guest.process().ok()?;
		let sender = self.expected().remove(&hello.unit)?;
		Some(Visit {
			guest,
			hello,
			process,
			sender,
			stop: self.stop.as_fd(),
		})
	}
}
