use listener::Notification;

use crate::first_use::FirstUse;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::doubt::DoubtList;
use crate::watch::effect::Effect;
use crate::watch::ended::{Ended, ended};
use crate::watch::finding::Finding;
use crate::watch::journal::{Journal, Page};
use crate::watch::left::Household;
use crate::watch::process_state::Underway;
use crate::watch::session_set::SessionSet;
use crate::watch::tally::Tally;
use crate::watch::thread_status::process_of;
use crate::watch::underway::{Order, UnderwayMap};

#[derive(Debug)]
pub(crate) struct Book {
	call_count: u64,
	changed_list: Vec<Changed>,
	doubt_list: DoubtList,
	ended_list: Vec<Ended>,
	household: Household,
	is_lost: bool,
	is_restricted: bool,
	journal: Journal,
	tally: Tally,
	underway_map: UnderwayMap,
}

#[derive(Debug)]
pub(crate) struct Notes {
	pub call_count: u64,
	pub changed_list: Vec<Changed>,
	pub ended_list: Vec<Ended>,
}

impl Book {
	fn apply(&mut self, finding: Finding, thread: u32, line: u64, page: &mut Page) {
		match finding {
			Finding::Changed(Changed::AnyPrivilege | Changed::Privilege(_))
				if self.is_restricted => {}
			Finding::Changed(changed) => {
				if !self.changed_list.contains(&changed) {
					self.changed_list.push(changed);
				}
			}
			Finding::Done(action) => page.run_log.done(action, line),
			Finding::Doubt(doubt) => self.doubt_list.add(doubt, thread, line),
			Finding::Folder(folder) => page.run_log.know_folder(&folder),
			Finding::Listing(folder, found) => page.run_log.first_listed(folder, found),
			Finding::Named(path, first) => page.run_log.first_used(path, first),
			Finding::NewSession(session) => self.household.add_session(session),
			Finding::OtherView(name) => {
				self.is_lost = true;
				page.run_log.unseen(Unseen::NotFollowed(format!(
					"`{name}` changed what a path means"
				)));
			}
			Finding::Seen(path, stamp) => {
				page.run_log.first_used(path, FirstUse::of_file(stamp));
			}
			Finding::Socket { is_own, name } => page.run_log.name_socket(is_own, name),
			Finding::TestCall(call) => page.run_log.started_test(call),
			Finding::Unseen(unseen) => page.run_log.unseen(unseen),
		}
	}

	fn arrived(&mut self, found: &Notification) -> u64 {
		self.call_count = self.call_count.saturating_add(1);
		self.tally.count(found.id);
		self.underway_map.forget(found.thread);
		let mut page = self.journal.page();
		self.doubt_list
			.close_before(found.thread, &mut page.run_log);
		page.next_line()
	}

	pub(crate) fn await_others(&mut self, effect: Effect) {
		let order = self
			.underway_map
			.await_before(effect, |thread| self.doubt_list.has_happened(thread));
		match order {
			Order::Kept(thread_list) => {
				let mut page = self.journal.page();
				self.doubt_list
					.close_passed(&thread_list, &mut page.run_log);
			}
			Order::Lost => {
				self.journal.page().run_log.unseen(Unseen::NotFollowed(
					"a path was changed and looked at in the same moment".to_owned(),
				));
			}
			Order::Untouched => {}
		}
	}

	pub(crate) fn close_every_doubt(&mut self) {
		self.doubt_list.close_all(&mut self.journal.page().run_log);
	}

	pub(crate) fn end(&mut self, process: u32) {
		self.ended_list.extend(ended(process));
	}

	pub(crate) fn end_all_left(&mut self) {
		for process in self.household.left_list() {
			self.end(process);
		}
	}

	pub(crate) fn end_caller(&mut self, found: &Notification) {
		let _line = self.arrived(found);
		self.end(process_of(found.thread));
	}

	pub(crate) const fn household(&mut self) -> &mut Household {
		&mut self.household
	}

	pub(crate) fn into_notes(mut self) -> Notes {
		self.close_every_doubt();
		if !self.tally.is_whole() {
			self.changed_list.push(Changed::Signal);
		}
		Notes {
			call_count: self.call_count,
			changed_list: self.changed_list,
			ended_list: self.ended_list,
		}
	}

	pub(crate) const fn is_lost(&self) -> bool {
		self.is_lost
	}

	pub(crate) fn line_alone(&mut self, found: &Notification) -> u64 {
		let line = self.arrived(found);
		self.await_others(Effect::Looks);
		self.doubt_list.postpone(line);
		line
	}

	pub(crate) fn line_beside_others(&mut self, found: &Notification) -> Option<u64> {
		if self.is_lost || self.underway_map.holds_back(Effect::Looks) {
			return None;
		}
		let line = self.arrived(found);
		self.doubt_list.postpone(line);
		Some(line)
	}

	pub(crate) fn look_again(&mut self, found: &Notification) {
		let one = Underway {
			number: found.number,
			thread: found.thread,
		};
		self.underway_map.look(one);
	}

	pub(crate) fn lose(&mut self, reason: String) {
		self.is_lost = true;
		self.journal
			.page()
			.run_log
			.unseen(Unseen::NotFollowed(reason));
	}

	pub(crate) fn lose_call(&mut self, id: u64) {
		self.tally.lose(id);
	}

	pub(crate) fn meet_the_end(&mut self, found: &Notification) {
		let _line = self.arrived(found);
		self.tally.end_at(found.id);
		self.household.know_witness(found.thread);
	}

	pub(crate) fn new(
		command: u32,
		is_restricted: bool,
		journal: Journal,
		session_set: SessionSet,
	) -> Self {
		Self {
			call_count: 0,
			changed_list: Vec::new(),
			doubt_list: DoubtList::default(),
			ended_list: Vec::new(),
			household: Household::new(command, session_set),
			is_lost: false,
			is_restricted,
			journal,
			tally: Tally::default(),
			underway_map: UnderwayMap::default(),
		}
	}

	pub(crate) fn note(&mut self, found: &Notification, finding_list: Vec<Finding>, line: u64) {
		let one = Underway {
			number: found.number,
			thread: found.thread,
		};
		self.underway_map.add(one, &finding_list);
		let journal = self.journal.clone();
		let mut page = journal.page();
		for finding in finding_list {
			self.apply(finding, found.thread, line, &mut page);
		}
	}
}
