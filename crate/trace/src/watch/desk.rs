use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};

use listener::Listener;

use crate::unseen::Unseen;
use crate::watch::book::{Book, Notes};
use crate::watch::cutter::{Cutter, Undecided};
use crate::watch::effect::{Effect, effect_of};
use crate::watch::ending::Ending;
use crate::watch::finding::Finding;
use crate::watch::known_look::{KnownLookSet, Look};
use crate::watch::memory::Memory;
use crate::watch::noted_call::NotedCall;
use crate::watch::pace::Pace;
use crate::watch::process_state::is_alive;
use crate::watch::question::Question;

const UNDECIDED: &str = "`check` could not tell where a program it started belongs";

#[derive(Debug)]
pub(crate) struct Desk {
	book: Mutex<Book>,
	cutter: Cutter,
	ending: Ending,
	execution_count: AtomicU64,
	gate: RwLock<()>,
	known_look_set: KnownLookSet,
	listener: Listener,
	pace: Mutex<Pace>,
}

impl Desk {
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

	pub(crate) fn book(&self) -> MutexGuard<'_, Book> {
		self.book.lock().unwrap_or_else(PoisonError::into_inner)
	}

	fn finding_list(
		&self,
		question: &Question,
		memory: &mut Memory,
		is_blind: bool,
	) -> Vec<Finding> {
		let found = question.finding_list(memory, self.cutter.part_view(), is_blind);
		if question.is_execution() {
			let _before = self.execution_count.fetch_add(1, Ordering::Release);
		}
		found
	}

	pub(crate) fn has_ending_begun(&self) -> bool {
		self.ending.has_begun()
	}

	pub(crate) fn into_notes(self) -> Notes {
		let has_ended_early = self.ending.has_begun();
		let mut book = self
			.book
			.into_inner()
			.unwrap_or_else(PoisonError::into_inner);
		if has_ended_early && let Some(known) = book.partition() {
			known.end_early();
		}
		book.into_notes()
	}

	fn is_served_beside_others(&self, question: &Question, memory: &mut Memory) -> bool {
		let _beside_others = self.gate.read().unwrap_or_else(PoisonError::into_inner);
		let Some(line) = self.book().line_beside_others(question.found()) else {
			return false;
		};
		let look = question.look(memory);
		let seen = look
			.as_ref()
			.and_then(|known| self.known_look_set.find(known));
		let mut unfollowed_list = Vec::new();
		if let Some(known) = seen {
			self.book().look_again(
				question.found(),
				known.finding_list,
				question.count_way(),
				line,
			);
		} else {
			unfollowed_list = self.look_first(question, look, line, memory);
		}
		let unfollowed = (!unfollowed_list.is_empty())
			.then(|| self.noted(question, unfollowed_list, line, memory));
		let answered = self.listener.go_on(question.found().id);
		if let Some(call) = unfollowed.filter(|_| answered.is_ok()) {
			self.book().note(call);
		}
		if answered.is_err() && self.may_go_on(question) {
			self.book().lose_call(question.found().id);
		}
		true
	}

	fn is_served_without_a_look(&self, question: &Question, memory: &mut Memory) -> bool {
		if question.is_the_end() {
			self.book().meet_the_end(question.found());
		} else if self.cutter.is_mark(question, memory) {
			let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
			self.known_look_set.forget();
			self.book().mark(question.found());
		} else if let Some(flag) = question.process_flag(memory) {
			let mut book = self.book();
			book.pass(question.found());
			if let Some(known) = book.partition() {
				known.expect_child(question.found().thread, flag);
			}
		} else if question.is_error_text() {
			self.book().pass(question.found());
		} else {
			return false;
		}
		let answered = self.listener.go_on(question.found().id);
		if answered.is_err() && !question.is_the_end() && self.may_go_on(question) {
			self.book().lose_call(question.found().id);
		}
		true
	}

	pub(crate) const fn listener(&self) -> &Listener {
		&self.listener
	}

	fn look_first(
		&self,
		question: &Question,
		look: Option<Look>,
		line: u64,
		memory: &mut Memory,
	) -> Vec<Finding> {
		let (unfollowed_list, finding_list): (Vec<Finding>, Vec<Finding>) = self
			.finding_list(question, memory, false)
			.into_iter()
			.partition(|finding| matches!(finding, Finding::Unseen(Unseen::NotFollowed(_))));
		if let Some(first) = look.filter(|_| unfollowed_list.is_empty()) {
			self.known_look_set.add(first, &finding_list);
		}
		let call = self.noted(question, finding_list, line, memory);
		self.book().note(call);
		unfollowed_list
	}

	fn may_go_on(&self, question: &Question) -> bool {
		!self.listener.holds_calls() && is_alive(question.found().thread)
	}

	pub(crate) fn new(listener: Listener, ending: Ending, book: Book, cutter: Cutter) -> Self {
		Self {
			book: Mutex::new(book),
			known_look_set: KnownLookSet::new(cutter.keeps_findings()),
			cutter,
			ending,
			execution_count: AtomicU64::new(0),
			gate: RwLock::new(()),
			listener,
			pace: Mutex::new(Pace::new()),
		}
	}

	fn noted(
		&self,
		question: &Question,
		finding_list: Vec<Finding>,
		line: u64,
		memory: &mut Memory,
	) -> NotedCall {
		let process = self
			.book()
			.partition()
			.and_then(|known| known.process_behind(question.found().thread));
		let start = self
			.cutter
			.start(question, &finding_list, memory, |thread| {
				self.book().partition()?.kin_of(thread)
			})
			.unwrap_or_else(|Undecided| {
				self.book()
					.tell_parts(&Unseen::NotFollowed(UNDECIDED.to_owned()));
				None
			});
		let call = NotedCall {
			process,
			start,
			..NotedCall::new(question.found(), line, question.count_way(), finding_list)
		};
		if call.needs_known_children() {
			self.book().prepare_a_cut(question.found().thread);
		}
		call
	}

	pub(crate) fn serve(&self, question: &Question, memory: &mut Memory) {
		if self.ending.has_begun() && !question.is_the_end() {
			self.book().end_caller(question.found());
			return;
		}
		self.pace
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.follow(question.found().thread, &self.listener);
		memory.follow(self.execution_count.load(Ordering::Acquire));
		if self.is_served_without_a_look(question, memory) {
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
		let finding_list = self.finding_list(question, memory, book.is_lost());
		if effect_of(&finding_list) == Effect::Moves {
			book.await_others(Effect::Moves);
		}
		if finding_list
			.iter()
			.any(|finding| matches!(finding, Finding::OtherView(_)))
		{
			book.close_every_doubt();
		}
		drop(book);
		let call = self.noted(question, finding_list, line, memory);
		let mut again = self.book();
		if self.answered(question, &mut again) {
			again.note(call);
		}
	}
}
