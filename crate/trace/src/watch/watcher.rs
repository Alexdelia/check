use std::os::fd::{BorrowedFd, OwnedFd};
use std::thread::{Builder, Scope, scope};

use launcher::Guest;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::watch::allowance::{Allowance, Allowed};
use crate::watch::book::Notes;
use crate::watch::desk::Desk;
use crate::watch::memory::{MOST_OPEN, Memory};
use crate::watch::question::Question;
use crate::watch::queue::Queue;
use crate::watch::wake::Wake;

const FILES_OF_A_HELPER: usize = 2;
const MOST_HELPERS: usize = 3;
pub const KEPT_FILE_COUNT: usize = MOST_OPEN + MOST_HELPERS * (MOST_OPEN + FILES_OF_A_HELPER);

#[derive(Debug)]
pub(crate) struct Watcher<'visit> {
	allowance: Allowance,
	desk: Desk,
	queue: Queue,
	stop: BorrowedFd<'visit>,
}

impl<'visit> Watcher<'visit> {
	fn has_everybody_gone(&self) -> bool {
		let mut waited = [PollFd::new(self.desk.listener(), PollFlags::IN)];
		poll(&mut waited, Some(&Timespec::default())).is_ok_and(|count| count > 0)
			&& waited.iter().all(|one| one.revents() == PollFlags::HUP)
	}

	fn help(&self, _place: &Allowed<()>) {
		let mut memory = self.memory();
		while self.queue.wait() {
			self.serve_waiting(&mut memory, || {});
		}
	}

	pub(crate) fn into_notes(self) -> Notes {
		self.desk.into_notes()
	}

	fn is_help_there<'scope, 'watcher>(
		&'watcher self,
		scope: &'scope Scope<'scope, 'watcher>,
	) -> bool {
		let Some(place) = self.allowance.hold(FILES_OF_A_HELPER, ()) else {
			return false;
		};
		Builder::new()
			.name("watcher".to_owned())
			.spawn_scoped(scope, move || self.help(&place))
			.is_ok()
	}

	fn left_list(&self) -> Vec<u32> {
		let mut book = self.desk.book();
		book.household().part_with_witness();
		book.household().reap();
		if self.has_everybody_gone() {
			Vec::new()
		} else {
			book.household().left_list()
		}
	}

	fn memory(&self) -> Memory {
		Memory::new(self.allowance.clone())
	}

	pub(crate) fn new(desk: Desk, stop: BorrowedFd<'visit>, allowance: Allowance) -> Self {
		Self {
			allowance,
			desk,
			queue: Queue::default(),
			stop,
		}
	}

	pub(crate) fn run<Told>(&self, command: &OwnedFd, guest: &Guest, tell_left: Told)
	where
		Told: FnOnce(Vec<u32>),
	{
		scope(|scope| {
			self.watch(scope, command, guest, tell_left);
			self.queue.close();
		});
	}

	fn serve_waiting(&self, memory: &mut Memory, mut call_for_help: impl FnMut()) {
		self.queue.take_all(self.desk.listener());
		while let Some(found) = self.queue.next() {
			if self.queue.is_too_long() {
				call_for_help();
			}
			self.desk.serve(&Question::from(found), memory);
			self.queue
				.take_all_unless_somebody_does(self.desk.listener());
		}
	}

	fn watch<'scope, 'watcher, Told>(
		&'watcher self,
		scope: &'scope Scope<'scope, 'watcher>,
		command: &OwnedFd,
		guest: &Guest,
		tell_left: Told,
	) where
		Told: FnOnce(Vec<u32>),
	{
		let mut awaited_list = vec![
			PollFd::new(guest, PollFlags::empty()),
			PollFd::new(command, PollFlags::IN),
		];
		let mut helper_count = 0;
		let mut memory = self.memory();
		let mut tell = Some(tell_left);
		loop {
			if tell.is_none() && self.desk.has_ending_begun() {
				self.desk.book().end_all_left();
			}
			match Wake::next(self.desk.listener(), self.stop, awaited_list.last()) {
				Wake::Asked => self.serve_waiting(&mut memory, || {
					if helper_count < MOST_HELPERS && self.is_help_there(scope) {
						helper_count = helper_count.saturating_add(1);
					}
				}),
				Wake::Ended => {
					let _: Option<PollFd<'_>> = awaited_list.pop();
					if awaited_list.is_empty() {
						if let Some(told) = tell.take() {
							told(self.left_list());
						}
					} else {
						if let Some(known) = self.desk.book().partition() {
							known.command_ended();
						}
						let _: Option<()> = guest.say_that_the_command_has_ended().ok();
					}
				}
				Wake::Nothing => self.desk.book().household().reap(),
				Wake::Over => {
					let mut book = self.desk.book();
					book.household().part_with_witness();
					return book.household().reap_last();
				}
				Wake::Stopped => {
					let reason = "`check` stopped watching before the end".to_owned();
					return self.desk.book().lose(reason);
				}
			}
		}
	}
}
