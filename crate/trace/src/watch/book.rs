use std::sync::Arc;

use listener::Notification;

use crate::first_use::FirstUse;
use crate::part_log::CountWay;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::cut::Division;
use crate::watch::doubt::{DoubtList, Settled};
use crate::watch::effect::Effect;
use crate::watch::ended::{Ended, ended};
use crate::watch::finding::Finding;
use crate::watch::interruption::{Interruption, SignalNews};
use crate::watch::journal::{Journal, Page};
use crate::watch::left::Household;
use crate::watch::noted_call::NotedCall;
use crate::watch::notes::Notes;
use crate::watch::part_call::PartCall;
use crate::watch::partition::Partition;
use crate::watch::process_state::Underway;
use crate::watch::session_set::SessionSet;
use crate::watch::signal_receiver::has_a_time_limit;
use crate::watch::tally::Tally;
use crate::watch::thread_status::process_of;
use crate::watch::underway::{Order, UnderwayMap};

const LOST_CALL: &str = "a call was cut by a signal";

#[derive(Debug)]
pub(crate) struct Book {
	call_count: u64,
	changed_list: Vec<Changed>,
	doubt_list: DoubtList,
	ended_list: Vec<Ended>,
	household: Household,
	interruption: Interruption,
	is_lost: bool,
	is_restricted: bool,
	journal: Journal,
	partition: Option<Partition>,
	tally: Tally,
	underway_map: UnderwayMap,
}

impl Book {
	fn apply(&mut self, finding: Finding, one: Underway, line: u64, page: &mut Page) {
		match finding {
			Finding::Changed(Changed::AnyPrivilege | Changed::Privilege(_))
				if self.is_restricted => {}
			Finding::Changed(changed) => {
				if !self.changed_list.contains(&changed) {
					self.changed_list.push(changed);
				}
			}
			Finding::Done(action) => page.run_log.done(action, line),
			Finding::Counted(_)
			| Finding::Document(_)
			| Finding::HandedOver(..)
			| Finding::Listed(_) => {}
			Finding::Doubt(doubt) => self.doubt_list.add(doubt, one, line),
			Finding::Folder(folder) => page.run_log.know_folder(&folder),
			Finding::Listing(folder, found) => page.run_log.first_listed(folder, found, line),
			Finding::Named(path, first) => page.run_log.first_used(path, first, line),
			Finding::NewSession(session) => self.household.add_session(session),
			Finding::OtherView(name) => {
				self.is_lost = true;
				page.run_log.unseen(Finding::unseen_behind(name));
			}
			Finding::Seen(path, stamp) => {
				page.run_log
					.first_used(path, FirstUse::of_file(stamp), line);
			}
			Finding::Unseen(unseen) => page.run_log.unseen(unseen),
		}
	}

	fn arrived(&mut self, found: &Notification) -> u64 {
		self.call_count = self.call_count.saturating_add(1);
		self.tally.count(found.id);
		self.underway_map.forget(found.thread);
		let settled_list = self.doubt_list.close_before(found.thread);
		self.settle(settled_list);
		self.journal.page().next_line()
	}

	pub(crate) fn await_others(&mut self, effect: Effect) {
		let order = self
			.underway_map
			.await_before(effect, |thread| self.doubt_list.has_happened(thread));
		match order {
			Order::Kept(thread_list) => {
				let settled_list = self.doubt_list.close_passed(&thread_list);
				self.settle(settled_list);
			}
			Order::Lost => {
				self.tell_everybody(Unseen::NotFollowed(
					"a path was changed and looked at in the same moment".to_owned(),
				));
			}
			Order::Untouched => {}
		}
	}

	pub(crate) fn close_every_doubt(&mut self) {
		let settled_list = self.doubt_list.close_all();
		self.settle(settled_list);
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

	pub(crate) fn hear_of_a_signal(&mut self, found: &Notification, news: Option<SignalNews>) {
		self.pass(found);
		self.interruption.hear(news);
	}

	pub(crate) const fn household(&mut self) -> &mut Household {
		&mut self.household
	}

	pub(crate) fn into_notes(mut self, are_calls_held: bool) -> Notes {
		self.close_every_doubt();
		if self
			.interruption
			.has_cut_a_call(&self.tally, are_calls_held)
		{
			self.changed_list.push(Changed::Signal);
			self.tell_parts(&Unseen::NotFollowed(LOST_CALL.to_owned()));
		}
		let (after_mark, part_list) = self
			.partition
			.map_or_else(Default::default, Partition::into_list);
		Notes {
			after_mark,
			call_count: self.call_count,
			changed_list: self.changed_list,
			ended_list: self.ended_list,
			part_list,
		}
	}

	pub(crate) const fn is_lost(&self) -> bool {
		self.is_lost
	}

	pub(crate) fn kin_of(&mut self, thread: u32) -> Option<(u32, u32)> {
		self.partition.as_mut()?.kin_of(thread)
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

	pub(crate) fn look_again(
		&mut self,
		found: &Notification,
		seen_list: Option<Arc<[Finding]>>,
		way: CountWay,
		line: u64,
	) {
		self.underway_map.look(Underway::of(found));
		if let (Some(known), Some(finding_list)) = (&mut self.partition, seen_list) {
			let call = PartCall {
				finding_list,
				is_repeated: true,
				line,
				one: Underway::of(found),
				start: None,
				way,
			};
			let _home = known.note(call, &self.doubt_list);
		}
	}

	pub(crate) fn lose(&mut self, reason: String) {
		self.is_lost = true;
		self.tell_everybody(Unseen::NotFollowed(reason));
	}

	pub(crate) fn lose_call(&mut self, id: u64) {
		self.tally.lose(id);
	}

	pub(crate) fn mark(&mut self, found: &Notification) {
		let line = self.line_alone(found);
		let settled_list = self.doubt_list.close_passed(&self.doubt_list.over_list());
		self.settle(settled_list);
		if let Some(known) = &mut self.partition {
			known.mark(line, &self.doubt_list);
		}
	}

	pub(crate) fn meet_the_end(&mut self, found: &Notification) {
		let _line = self.arrived(found);
		self.tally.end_at(found.id);
		self.household.know_witness(found.thread);
	}

	pub(crate) fn new(
		command: u32,
		is_restricted: bool,
		division: &Division,
		journal: Journal,
		session_set: SessionSet,
	) -> Self {
		Self {
			call_count: 0,
			changed_list: Vec::new(),
			doubt_list: DoubtList::default(),
			ended_list: Vec::new(),
			household: Household::new(command, session_set),
			interruption: Interruption::at_the_start(has_a_time_limit(command)),
			is_lost: false,
			is_restricted,
			journal,
			partition: Partition::new(command, division),
			tally: Tally::default(),
			underway_map: UnderwayMap::default(),
		}
	}

	pub(crate) fn note(&mut self, call: NotedCall) {
		self.underway_map.add(call.one, &call.finding_list);
		self.interruption.meet(&call.finding_list);
		let home = self
			.partition
			.as_mut()
			.map(|known| known.note(PartCall::from(&call), &self.doubt_list));
		let journal = self.journal.clone();
		let mut page = journal.page();
		for finding in call.finding_list {
			self.apply(finding, call.one, call.line, &mut page);
		}
		if let Some(known) = home {
			self.doubt_list
				.count_for(&known.shared_by, &known.part_list);
		}
	}

	pub(crate) fn pass(&mut self, found: &Notification) {
		let _line = self.arrived(found);
	}

	pub(crate) fn prepare_a_cut(&mut self, thread: u32) {
		if let Some(known) = &mut self.partition {
			known.prepare_a_cut(thread);
		}
	}

	fn settle(&mut self, settled_list: Vec<Settled>) {
		let mut page = self.journal.page();
		for settled in settled_list {
			for action in &settled.action_list {
				let child_list = page.run_log.child_list(action);
				if let Some(known) = &mut self.partition {
					known.done(&settled, action, &child_list);
				}
				page.run_log
					.done_with(action.clone(), settled.line, &child_list);
			}
		}
	}

	pub(crate) fn tell_everybody(&mut self, unseen: Unseen) {
		self.tell_parts(&unseen);
		self.journal.page().run_log.unseen(unseen);
	}

	pub(crate) fn tell_parts(&mut self, unseen: &Unseen) {
		if let Some(known) = &mut self.partition {
			known.tell_everybody(unseen);
		}
	}
}
