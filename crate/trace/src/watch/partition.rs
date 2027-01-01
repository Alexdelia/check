use std::collections::BTreeMap;
use std::mem;

use crate::action::Action;
use crate::part::Part;
use crate::part_log::PartLog;
use crate::trace_text::Trace;
use crate::unseen::Unseen;
use crate::watch::cut::Division;
use crate::watch::doubt::{DoubtList, Settled};
use crate::watch::family::Family;
use crate::watch::look_memo::LookMemo;
use crate::watch::part_arena::PartId;
use crate::watch::part_call::PartCall;
use crate::watch::process_state::{is_alive, may_be_under_way};

const FEW: usize = 64;

#[derive(Debug)]
pub(crate) struct Partition {
	after_mark: Option<PartLog>,
	family: Option<Family>,
	known_count: usize,
	last_call_map: BTreeMap<(u32, u32), PartCall>,
	look_memo: LookMemo,
	under_way_list: Vec<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct Home {
	pub part_list: Vec<PartId>,
	pub shared_by: Vec<u32>,
}

impl Partition {
	fn cut(&mut self, process: u32, line: u64, doubt_list: &DoubtList) -> Home {
		let under_way_list = mem::take(&mut self.under_way_list);
		let Some(family) = &mut self.family else {
			return Home::default();
		};
		let Some(part) = family.divided(process) else {
			return Home::default();
		};
		family.log(part).begin_at(line);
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

	pub(crate) fn done(&mut self, settled: &Settled, action: &Action, child_list: &[Vec<u8>]) {
		if let Some(log) = &mut self.after_mark {
			log.done(action.clone(), settled.line, child_list);
		}
		if let Some(family) = &mut self.family {
			for part in &settled.part_list {
				family
					.log(*part)
					.done(action.clone(), settled.line, child_list);
			}
		}
	}

	pub(crate) fn into_list(mut self) -> (Option<Trace>, Vec<Part>) {
		if let Some(family) = &mut self.family {
			self.look_memo.tell(family);
		}
		let after_mark = self.after_mark.map(|log| log.into_trace().0);
		let part_list = self.family.map_or_default(Family::into_part_list);
		(after_mark, part_list)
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
		for call in self.last_call_map.values() {
			if may_be_under_way(call.one) {
				call.write_again(&mut log, doubt_list.holds(call.one.thread));
			}
		}
		self.after_mark = Some(log);
	}

	pub(crate) fn new(command: u32, division: &Division) -> Option<Self> {
		(division.cut.is_some() || division.mark.is_some()).then(|| Self {
			after_mark: None,
			family: division
				.cut
				.as_ref()
				.map(|cut| Family::new(command, cut.document_folder.is_some())),
			known_count: 0,
			last_call_map: BTreeMap::new(),
			look_memo: LookMemo::default(),
			under_way_list: Vec::new(),
		})
	}

	pub(crate) fn note(&mut self, mut call: PartCall, doubt_list: &DoubtList) -> Home {
		if let Some(log) = &mut self.after_mark {
			call.write(log);
		}
		let Some(family) = &mut self.family else {
			self.keep_last(0, call);
			return Home::default();
		};
		family.tell_what_reaches_everybody(&call);
		let thread = call.one.thread;
		let Some(process) = family.process_behind(thread) else {
			call.write(family.log(PartId::OF_EVERYBODY));
			return Home {
				part_list: vec![PartId::OF_EVERYBODY],
				shared_by: Vec::new(),
			};
		};
		if call.writes_document_of(process) {
			return self.cut(process, call.line, doubt_list);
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

	pub(crate) fn prepare_a_cut(&mut self, thread: u32) {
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
			.map(|(_, call)| call.one)
			.filter(|one| one.thread != thread && may_be_under_way(*one))
			.map(|one| one.thread)
			.collect();
	}

	pub(crate) fn tell_everybody(&mut self, unseen: &Unseen) {
		if let Some(log) = &mut self.after_mark {
			log.unseen(unseen.clone());
		}
		if let Some(family) = &mut self.family {
			family.log(PartId::OF_EVERYBODY).unseen(unseen.clone());
		}
	}
}
