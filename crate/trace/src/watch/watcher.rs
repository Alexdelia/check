use std::os::fd::{BorrowedFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::thread::{Builder, Scope, scope};

use launcher::Guest;
use listener::Listener;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::watch::book::Book;
use crate::watch::changed::Changed;
use crate::watch::effect::{Effect, effect_of};
use crate::watch::finding::Finding;
use crate::watch::known_look::{KnownLookSet, Look};
use crate::watch::memory::Memory;
use crate::watch::pace::Pace;
use crate::watch::process_state::is_alive;
use crate::watch::question::Question;
use crate::watch::queue::Queue;
use crate::watch::wake::Wake;

const MOST_HELPERS: usize = 3;

#[derive(Debug)]
pub(crate) struct Watcher<'visit> {
	book: Mutex<Book>,
	execution_count: AtomicU64,
	gate: RwLock<()>,
	known_look_set: KnownLookSet,
	listener: Listener,
	pace: Mutex<Pace>,
	queue: Queue,
	stop: BorrowedFd<'visit>,
}

impl<'visit> Watcher<'visit> {
	fn answered(&self, question: &Question, book: &mut Book) -> bool {
		let id = question.found().id;
		let answered = if question.is_refused() {
			self.listener.refuse(id)
		} else {
			self.listener.go_on(id)
		};
		if answered.is_err() && self.may_go_on(question) {
			book.lose_call(id);
		}
		answered.is_ok()
	}

	fn book(&self) -> MutexGuard<'_, Book> {
		self.book.lock().unwrap_or_else(PoisonError::into_inner)
	}

	fn has_everybody_gone(&self) -> bool {
		let mut waited = [PollFd::new(&self.listener, PollFlags::IN)];
		poll(&mut waited, Some(&Timespec::default())).is_ok_and(|count| count > 0)
			&& waited.iter().all(|one| one.revents() == PollFlags::HUP)
	}

	fn help(&self) {
		let mut memory = Memory::default();
		while self.queue.wait() {
			self.serve_waiting(&mut memory, || {});
		}
	}

	pub(crate) fn into_changed_list(self) -> Vec<Changed> {
		self.book
			.into_inner()
			.unwrap_or_else(PoisonError::into_inner)
			.into_changed_list()
	}

	fn is_help_there<'scope, 'watcher>(
		&'watcher self,
		scope: &'scope Scope<'scope, 'watcher>,
	) -> bool {
		Builder::new()
			.name("watcher".to_owned())
			.spawn_scoped(scope, || self.help())
			.is_ok()
	}

	fn is_served_beside_others(&self, question: &Question, memory: &mut Memory) -> bool {
		let _beside_others = self.gate.read().unwrap_or_else(PoisonError::into_inner);
		let Some(line) = self.book().line_beside_others(question.found()) else {
			return false;
		};
		let look = question.look(memory);
		if look
			.as_ref()
			.is_some_and(|known| self.known_look_set.contains(known))
		{
			self.book().look_again(question.found());
		} else {
			self.look_first(question, look, line, memory);
		}
		let answered = self.listener.go_on(question.found().id);
		if answered.is_err() && self.may_go_on(question) {
			self.book().lose_call(question.found().id);
		}
		true
	}

	fn left_list(&self) -> Vec<u32> {
		let mut book = self.book();
		book.household().part_with_witness();
		book.household().reap();
		if self.has_everybody_gone() {
			Vec::new()
		} else {
			book.household().left_list()
		}
	}

	fn look_first(&self, question: &Question, look: Option<Look>, line: u64, memory: &mut Memory) {
		let finding_list = question.finding_list(memory, false);
		if question.is_execution() {
			let _before = self.execution_count.fetch_add(1, Ordering::Release);
		}
		if let Some(first) = look {
			self.known_look_set.add(first, &finding_list);
		}
		self.book().note(question.found(), finding_list, line);
	}

	fn may_go_on(&self, question: &Question) -> bool {
		!self.listener.holds_calls() && is_alive(question.found().thread)
	}

	pub(crate) fn new(listener: Listener, stop: BorrowedFd<'visit>, book: Book) -> Self {
		Self {
			book: Mutex::new(book),
			execution_count: AtomicU64::new(0),
			gate: RwLock::new(()),
			known_look_set: KnownLookSet::default(),
			listener,
			pace: Mutex::new(Pace::new()),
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

	fn serve(&self, question: &Question, memory: &mut Memory) {
		self.pace
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.follow(question.found().thread, &self.listener);
		memory.follow(self.execution_count.load(Ordering::Acquire));
		if question.is_the_end() {
			self.book().meet_the_end(question.found());
			let _: Option<()> = self.listener.go_on(question.found().id).ok();
			return;
		}
		if !question.is_only_a_look() || !self.is_served_beside_others(question, memory) {
			self.serve_alone(question, memory);
		}
	}

	fn serve_alone(&self, question: &Question, memory: &mut Memory) {
		let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
		let mut book = self.book();
		self.known_look_set.forget();
		let line = book.line_alone(question.found());
		let finding_list = question.finding_list(memory, book.is_lost());
		if question.is_execution() {
			let _before = self.execution_count.fetch_add(1, Ordering::Release);
		}
		if effect_of(&finding_list) == Effect::Moves {
			book.await_others(Effect::Moves);
		}
		if finding_list
			.iter()
			.any(|finding| matches!(finding, Finding::OtherView(_)))
		{
			book.close_every_doubt();
		}
		if self.answered(question, &mut book) {
			book.note(question.found(), finding_list, line);
		}
	}

	fn serve_waiting(&self, memory: &mut Memory, mut call_for_help: impl FnMut()) {
		self.queue.take_all(&self.listener);
		while let Some(found) = self.queue.next() {
			if self.queue.is_too_long() {
				call_for_help();
			}
			self.serve(&Question::from(found), memory);
			self.queue.take_all_unless_somebody_does(&self.listener);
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
		let mut memory = Memory::default();
		let mut tell = Some(tell_left);
		loop {
			match Wake::next(&self.listener, self.stop, awaited_list.last()) {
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
						let _: Option<()> = guest.say_that_the_command_has_ended().ok();
					}
				}
				Wake::Nothing => self.book().household().reap(),
				Wake::Over => {
					let mut book = self.book();
					book.household().part_with_witness();
					return book.household().reap_last();
				}
				Wake::Stopped => {
					let reason = "`check` stopped watching before the end".to_owned();
					return self.book().lose(reason);
				}
			}
		}
	}
}
