use std::io::{self, ErrorKind};
use std::mem;
use std::os::fd::{BorrowedFd, OwnedFd};

use launcher::{Architecture, Call, Deed, Guest};
use listener::{Listener, MARK, Notification};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::run_log::RunLog;
use crate::trace_text::Trace;
use crate::unseen::Unseen;
use crate::watch::caller::Caller;
use crate::watch::changed::Changed;
use crate::watch::doubt::DoubtList;
use crate::watch::effect::{Effect, effect_of};
use crate::watch::finding::Finding;
use crate::watch::left::Household;
use crate::watch::memory::Memory;
use crate::watch::pace::Pace;
use crate::watch::process_state::{Underway, is_alive};
use crate::watch::tally::Tally;
use crate::watch::understanding::understood;
use crate::watch::underway::{Order, UnderwayMap};
use crate::watch::wake::Wake;

#[derive(Debug)]
pub(crate) struct Watcher<'visit> {
	changed_list: Vec<Changed>,
	doubt_list: DoubtList,
	household: Household,
	is_lost: bool,
	is_restricted: bool,
	line: u64,
	listener: Listener,
	memory: Memory,
	pace: Pace,
	run_log: RunLog,
	stop: BorrowedFd<'visit>,
	tally: Tally,
	underway_map: UnderwayMap,
}

impl<'visit> Watcher<'visit> {
	fn answered(&mut self, found: &Notification, finding_list: Vec<Finding>) {
		let one = Underway {
			number: found.number,
			thread: found.thread,
		};
		self.underway_map.add(one, &finding_list);
		for finding in finding_list {
			self.apply(finding, found.thread);
		}
	}

	fn apply(&mut self, finding: Finding, thread: u32) {
		match finding {
			Finding::Changed(Changed::AnyPrivilege | Changed::Privilege(_))
				if self.is_restricted => {}
			Finding::Changed(changed) => {
				if !self.changed_list.contains(&changed) {
					self.changed_list.push(changed);
				}
			}
			Finding::Done(action) => self.run_log.done(action, self.line),
			Finding::Doubt(doubt) => self.doubt_list.add(doubt, thread, self.line),
			Finding::Folder(folder) => self.run_log.know_folder(&folder),
			Finding::NewSession(session) => self.household.add_session(session),
			Finding::OtherView(name) => {
				self.lose(format!("`{name}` changed what a path means"));
			}
			Finding::Socket { is_own, name } => self.run_log.name_socket(is_own, name),
			Finding::Unseen(unseen) => self.run_log.unseen(unseen),
		}
	}

	fn await_others(&mut self, effect: Effect) {
		let order = self
			.underway_map
			.await_before(effect, |thread| self.doubt_list.has_happened(thread));
		match order {
			Order::Kept(thread_list) => self
				.doubt_list
				.close_passed(&thread_list, &mut self.run_log),
			Order::Lost => self.run_log.unseen(Unseen::NotFollowed(
				"a path was changed and looked at in the same moment".to_owned(),
			)),
			Order::Untouched => {}
		}
	}

	fn has_everybody_gone(&self) -> bool {
		let mut waited = [PollFd::new(&self.listener, PollFlags::IN)];
		poll(&mut waited, Some(&Timespec::default())).is_ok_and(|count| count > 0)
			&& waited.iter().all(|one| one.revents() == PollFlags::HUP)
	}

	pub(crate) fn into_trace(mut self) -> (Trace, Vec<Changed>) {
		self.doubt_list.close_all(&mut self.run_log);
		if !self.tally.is_whole() {
			self.changed_list.push(Changed::Signal);
		}
		(self.run_log.into_trace(), self.changed_list)
	}

	fn left_list(&mut self) -> Vec<u32> {
		self.household.part_with_witness();
		self.household.reap();
		if self.has_everybody_gone() {
			Vec::new()
		} else {
			self.household.left_list()
		}
	}

	fn lose(&mut self, reason: String) {
		self.is_lost = true;
		self.run_log.unseen(Unseen::NotFollowed(reason));
	}

	pub(crate) fn new(
		listener: Listener,
		stop: BorrowedFd<'visit>,
		command: u32,
		is_restricted: bool,
	) -> Self {
		Self {
			changed_list: Vec::new(),
			doubt_list: DoubtList::default(),
			household: Household::new(command),
			is_lost: false,
			is_restricted,
			line: 0,
			listener,
			memory: Memory::default(),
			pace: Pace::new(),
			run_log: RunLog::default(),
			stop,
			tally: Tally::default(),
			underway_map: UnderwayMap::default(),
		}
	}

	pub(crate) fn run<Told>(&mut self, command: &OwnedFd, guest: &Guest, tell_left: Told)
	where
		Told: FnOnce(Vec<u32>),
	{
		let mut awaited_list = vec![
			PollFd::new(guest, PollFlags::empty()),
			PollFd::new(command, PollFlags::IN),
		];
		let mut tell = Some(tell_left);
		loop {
			match Wake::next(&self.listener, self.stop, awaited_list.last()) {
				Wake::Asked => self.serve(),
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
				Wake::Nothing => self.household.reap(),
				Wake::Over => {
					self.household.part_with_witness();
					return self.household.reap_last();
				}
				Wake::Stopped => {
					return self.lose("`check` stopped watching before the end".to_owned());
				}
			}
		}
	}

	fn serve(&mut self) {
		let Ok(found) = self.listener.receive() else {
			return;
		};
		self.line = self.line.saturating_add(1);
		self.tally.count(found.id);
		self.pace.follow(found.thread, &self.listener);
		self.underway_map.forget(found.thread);
		self.doubt_list
			.close_before(found.thread, &mut self.run_log);
		if is_the_end(&found) {
			self.tally.end_at(found.id);
			self.household.know_witness(found.thread);
			let _: Option<()> = self.listener.go_on(found.id).ok();
			return;
		}
		let call = Architecture::of(found.architecture).and_then(|known| known.call(found.number));
		self.await_others(Effect::Looks);
		self.doubt_list.postpone(self.line);
		let finding_list = self.understand(&found, call);
		if effect_of(&finding_list) == Effect::Moves {
			self.await_others(Effect::Moves);
		}
		if finding_list
			.iter()
			.any(|finding| matches!(finding, Finding::OtherView(_)))
		{
			self.doubt_list.close_all(&mut self.run_log);
		}
		let answered = if call.map(Call::deed) == Some(Deed::AsyncRing) {
			self.listener.refuse(found.id)
		} else {
			self.listener.go_on(found.id)
		};
		if answered.is_ok() {
			return self.answered(&found, finding_list);
		}
		if is_alive(found.thread) {
			self.tally.lose(found.id);
		}
	}

	fn understand(&mut self, found: &Notification, call: Option<&'static Call>) -> Vec<Finding> {
		let mut caller = Caller {
			argument_list: found.argument_list,
			finding_list: Vec::new(),
			is_blind: self.is_lost,
			is_short: Architecture::of(found.architecture) == Some(Architecture::I386),
			memory: &mut self.memory,
			thread: found.thread,
		};
		let answer = call.map_or_else(
			|| Err(ErrorKind::Unsupported.into()),
			|known| understood(&mut caller, known),
		);
		let mut finding_list = mem::take(&mut caller.finding_list);
		if let Err(error) = answer {
			finding_list.push(not_followed(call.map(Call::name), &error));
		}
		if call.is_some_and(|known| matches!(known.deed(), Deed::Execute(..))) {
			self.memory.forget();
		}
		finding_list
	}
}

fn is_the_end(found: &Notification) -> bool {
	let [first, ..] = found.argument_list;
	let is_filter = Architecture::of(found.architecture)
		.and_then(|known| known.call(found.number))
		.is_some_and(|call| call.deed() == Deed::Filter);
	is_filter && first == u64::from(MARK)
}

fn not_followed(name: Option<&str>, error: &io::Error) -> Finding {
	let text = name.map_or_else(
		|| "a system call of another kind of processor".to_owned(),
		|call| format!("a path of `{call}` could not be read: {error}"),
	);
	Finding::Unseen(Unseen::NotFollowed(text))
}
