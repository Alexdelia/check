use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use crate::part_log::PartLog;
use crate::trace_text::Trace;
use crate::unseen::Unseen;
use crate::watch::cut::Division;
use crate::watch::document_trial::DocumentTrial;
use crate::watch::doubt::{DoubtList, Settled};
use crate::watch::family::Family;
use crate::watch::finding::Finding;
use crate::watch::halt::Halt;
use crate::watch::look_memo::LookMemo;
use crate::watch::part_arena::PartId;
use crate::watch::part_call::{PartCall, write_what_was_done};
use crate::watch::part_list::PartedRun;
use crate::watch::process_state::{is_alive, may_be_under_way};

const ENDED_EARLY: &str = "`check` ended it before its end";
const FEW: usize = 64;

#[derive(Debug)]
pub(crate) struct Partition {
	after_mark: Option<PartLog>,
	document_trial_map: BTreeMap<u32, DocumentTrial>,
	family: Option<Family>,
	known_count: usize,
	last_call_map: BTreeMap<(u32, u32), PartCall>,
	lasting_set: BTreeSet<Unseen>,
	look_memo: LookMemo,
	under_way_list: Vec<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct Home {
	pub part_list: Vec<PartId>,
	pub shared_by: Vec<u32>,
}

impl Partition {
	pub(crate) fn command_ended(&mut self) {
		if let Some(family) = &mut self.family {
			family.command_ended();
		}
	}

	pub(crate) fn conclude_document(&mut self, settled: &mut Settled) {
		let trial = self.document_trial_map.remove(&settled.thread);
		if let Some(known) = trial.filter(|_| settled.has_failed)
			&& let Some(family) = &mut self.family
		{
			settled.part_list.push(family.take_back(&known));
		}
	}

	fn cut(&mut self, process: u32, document: &PartCall, doubt_list: &DoubtList) -> Home {
		let under_way_list = mem::take(&mut self.under_way_list);
		let Some(family) = &mut self.family else {
			return Home::default();
		};
		if family.has_halted() {
			return Home::default();
		}
		let Some(trial) = family.divided(process) else {
			return Home::default();
		};
		if document.is_creation() {
			let _: Option<DocumentTrial> =
				self.document_trial_map.insert(document.one.thread, trial);
		}
		let part = trial.next;
		family.log(part).begin_at(document.line);
		let mut shared_by = Vec::new();
		for call in self
			.last_call_map
			.range((process, 0)..=(process, u32::MAX))
			.map(|(_, call)| call)
			.filter(|call| under_way_list.contains(&call.one.thread))
		{
			call.write_again(family.log(part), doubt_list.holds(call.one.thread));
			shared_by.push(call.one.thread);
		}
		Home {
			part_list: vec![part],
			shared_by,
		}
	}

	pub(crate) fn done(
		&mut self,
		settled: &Settled,
		finding_list: &[Finding],
		child_list: &[Vec<u8>],
	) {
		if let Some(log) = &mut self.after_mark {
			write_what_was_done(log, finding_list, settled.line, child_list);
		}
		if let Some(family) = &mut self.family {
			for part in &settled.part_list {
				write_what_was_done(family.log(*part), finding_list, settled.line, child_list);
			}
		}
	}

	pub(crate) fn end_early(&mut self) {
		if !self.family.as_ref().is_some_and(Family::has_halted) {
			self.tell_everybody(&Unseen::NotFollowed(ENDED_EARLY.to_owned()));
		}
	}

	pub(crate) fn expect_child(&mut self, thread: u32, flag: u32) {
		if let Some(family) = &mut self.family {
			family.expect_child(thread, flag);
		}
	}

	pub(crate) fn into_list(mut self) -> (Option<Trace>, PartedRun) {
		if let Some(family) = &mut self.family {
			self.look_memo.tell(family);
		}
		let after_mark = self.after_mark.map(|log| log.into_trace().0);
		let parted_run = self.family.map_or_default(Family::into_parted_run);
		(after_mark, parted_run)
	}

	fn keep_last(&mut self, process: u32, call: PartCall) {
		let owner = (process, call.one.thread);
		match self.last_call_map.get_mut(&owner) {
			Some(known) if known.line == call.line => {
				known.join(&call);
				return;
			}
			Some(known) => *known = call,
			None => drop(self.last_call_map.insert(owner, call)),
		}
		if self.last_call_map.len() > self.known_count.saturating_mul(2).max(FEW) {
			self.last_call_map
				.retain(|(_, thread), _| is_alive(*thread));
			self.known_count = self.last_call_map.len();
		}
	}

	pub(crate) fn kin_of(&mut self, thread: u32) -> Option<(u32, u32)> {
		self.family.as_mut()?.kin_of(thread)
	}

	pub(crate) fn mark(&mut self, line: u64, doubt_list: &DoubtList) {
		if self.after_mark.is_some() {
			return;
		}
		let mut log = PartLog::default();
		log.begin_at(line);
		for unseen in &self.lasting_set {
			log.unseen(unseen.clone());
		}
		for call in self.last_call_map.values() {
			if is_under_way(call, doubt_list) {
				call.write_again(&mut log, doubt_list.holds(call.one.thread));
			}
		}
		self.after_mark = Some(log);
	}

	pub(crate) fn new(command: u32, division: &Division, halt: &Halt) -> Option<Self> {
		division.is_any().then(|| Self {
			after_mark: None,
			document_trial_map: BTreeMap::new(),
			family: division
				.cut
				.as_ref()
				.map(|cut| Family::new(command, cut.document_folder.is_some(), halt.clone())),
			known_count: 0,
			last_call_map: BTreeMap::new(),
			lasting_set: BTreeSet::new(),
			look_memo: LookMemo::default(),
			under_way_list: Vec::new(),
		})
	}

	pub(crate) fn note(&mut self, mut call: PartCall, doubt_list: &DoubtList) -> Home {
		self.lasting_set
			.extend(call.finding_list.iter().filter_map(Finding::lasting));
		if let Some(log) = &mut self.after_mark {
			call.write(log);
		}
		let Some(family) = &mut self.family else {
			self.keep_last(0, call);
			return Home::default();
		};
		family.tell_what_reaches_everybody(&call);
		let thread = call.one.thread;
		let Some(process) = call.process else {
			call.write(family.log(PartId::OF_EVERYBODY));
			return Home {
				part_list: vec![PartId::OF_EVERYBODY],
				shared_by: vec![thread],
			};
		};
		if call.writes_document_of(process) {
			return self.cut(process, &call, doubt_list);
		}
		let part_list = family.home_of(process, &mut call);
		for part in &part_list {
			if !self.look_memo.has_counted(&call, *part, family) {
				call.write(family.log(*part));
			}
		}
		self.keep_last(process, call);
		Home {
			part_list,
			shared_by: vec![thread],
		}
	}

	pub(crate) fn prepare_a_cut(&mut self, thread: u32, doubt_list: &DoubtList) {
		let Some(process) = self
			.family
			.as_mut()
			.and_then(|family| family.met_children_of(thread))
		else {
			return;
		};
		self.under_way_list = self
			.last_call_map
			.range((process, 0)..=(process, u32::MAX))
			.filter(|(_, call)| call.one.thread != thread && is_under_way(call, doubt_list))
			.map(|(_, call)| call.one.thread)
			.collect();
	}

	pub(crate) fn process_behind(&mut self, thread: u32) -> Option<u32> {
		self.family.as_mut()?.process_behind(thread)
	}

	pub(crate) fn tell_everybody(&mut self, unseen: &Unseen) {
		let _: bool = self.lasting_set.insert(unseen.clone());
		if let Some(log) = &mut self.after_mark {
			log.unseen(unseen.clone());
		}
		if let Some(family) = &mut self.family {
			family.log(PartId::OF_EVERYBODY).unseen(unseen.clone());
		}
	}
}

fn is_under_way(call: &PartCall, doubt_list: &DoubtList) -> bool {
	let thread = call.one.thread;
	let is_settled = !doubt_list.holds(thread) || doubt_list.has_happened(thread);
	!(call.is_in_doubt() && is_settled) && may_be_under_way(call.one)
}
