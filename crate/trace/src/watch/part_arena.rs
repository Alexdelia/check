use std::iter;
use std::mem;
use std::sync::Arc;

use crate::part_log::PartLog;
use crate::unseen::Unseen;
use crate::watch::image_trail::Image;
use crate::watch::program::Program;
use crate::watch::start_trial::StartTrial;

const UNSURE_START: &str = "nobody saw whether a program of it began";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct PartId(usize);

#[derive(Debug)]
pub(crate) struct PartArena {
	pub entry_list: Vec<Entry>,
	pub everybody: PartLog,
}

#[derive(Debug, Default)]
pub(crate) struct Entry {
	pub before: Option<PartId>,
	pub end: PartEnd,
	pub is_apart: bool,
	pub is_started_apart: bool,
	pub is_taken_back: bool,
	pub log: PartLog,
	pub orphan: Option<Orphan>,
	pub parent: Option<PartId>,
	pub process: u32,
	pub program: Arc<Program>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LastPart {
	pub end: PartEnd,
	pub part: PartId,
	pub process: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PartEnd {
	pub is_open: bool,
	pub was_at_work: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Orphan {
	pub first: PartId,
	pub image: Image,
}

impl PartId {
	pub(crate) const OF_EVERYBODY: Self = Self(0);
	pub(crate) const OF_THE_COMMAND: Self = Self(1);

	pub(crate) const fn index(self) -> Option<usize> {
		self.0.checked_sub(1)
	}
}

impl Entry {
	pub(crate) const fn begins_at_a_cut(&self) -> bool {
		self.before.is_some() || self.is_started_apart
	}
}

impl PartArena {
	fn add(&mut self, entry: Entry) -> PartId {
		self.entry_list.push(entry);
		PartId(self.entry_list.len())
	}

	pub(crate) fn add_after(&mut self, before: PartId) -> PartId {
		let Some(entry) = self.entry(before) else {
			return PartId::OF_EVERYBODY;
		};
		let next = Entry {
			before: Some(before),
			is_apart: true,
			parent: entry.parent,
			orphan: entry.orphan,
			process: entry.process,
			program: Arc::clone(&entry.program),
			..Entry::default()
		};
		self.add(next)
	}

	pub(crate) fn add_child(
		&mut self,
		parent: PartId,
		process: u32,
		program: Arc<Program>,
	) -> PartId {
		self.add(Entry {
			parent: Some(parent),
			process,
			program,
			..Entry::default()
		})
	}

	pub(crate) fn add_orphan(
		&mut self,
		image: Image,
		process: u32,
		program: Arc<Program>,
	) -> PartId {
		let first = PartId(self.entry_list.len().saturating_add(1));
		self.add(Entry {
			orphan: Some(Orphan { first, image }),
			parent: Some(PartId::OF_EVERYBODY),
			process,
			program,
			..Entry::default()
		})
	}

	pub(crate) fn add_start(
		&mut self,
		before: PartId,
		process: u32,
		program: Arc<Program>,
	) -> PartId {
		self.add(Entry {
			is_apart: true,
			is_started_apart: true,
			parent: Some(before),
			process,
			program,
			..Entry::default()
		})
	}

	pub(crate) fn doubt_start(&mut self, before: PartId, trial: Option<&StartTrial>) {
		let next = trial.and_then(|known| known.next);
		for part in iter::once(before).chain(next) {
			self.log(part)
				.unseen(Unseen::NotFollowed(UNSURE_START.to_owned()));
		}
	}

	pub(crate) fn entry(&self, id: PartId) -> Option<&Entry> {
		self.entry_list.get(id.index()?)
	}

	pub(crate) fn entry_mut(&mut self, id: PartId) -> Option<&mut Entry> {
		self.entry_list.get_mut(id.index()?)
	}

	pub(crate) fn home(&self, id: PartId) -> PartId {
		let mut current = id;
		while let Some(entry) = self.entry(current).filter(|entry| !entry.is_apart) {
			current = entry.parent.unwrap_or(PartId::OF_EVERYBODY);
		}
		current
	}

	pub(crate) fn id_list(&self) -> impl Iterator<Item = PartId> + use<> {
		(1..=self.entry_list.len()).map(PartId)
	}

	pub(crate) fn known_log(&self, id: PartId) -> &PartLog {
		self.entry(id).map_or(&self.everybody, |entry| &entry.log)
	}

	pub(crate) fn log(&mut self, id: PartId) -> &mut PartLog {
		match id.index().and_then(|at| self.entry_list.get_mut(at)) {
			Some(entry) => &mut entry.log,
			None => &mut self.everybody,
		}
	}

	pub(crate) fn new(command: u32) -> Self {
		Self {
			entry_list: vec![Entry {
				is_apart: true,
				process: command,
				..Entry::default()
			}],
			everybody: PartLog::default(),
		}
	}

	pub(crate) fn part_what_was_cut(&mut self) {
		let before_list: Vec<PartId> = self
			.entry_list
			.iter()
			.filter_map(|entry| entry.before)
			.collect();
		for before in before_list {
			let whole = self.without_a_taken_back(before);
			if let Some(entry) = self.entry_mut(whole) {
				entry.is_apart = true;
			}
		}
	}

	pub(crate) fn rejoin(&mut self, before: PartId, next: PartId) {
		if let Some(entry) = self.entry_mut(next) {
			entry.before = None;
			entry.is_apart = false;
			entry.is_taken_back = true;
			entry.is_started_apart = false;
			entry.orphan = None;
			entry.parent = Some(before);
		}
	}

	pub(crate) fn take_back_start(&mut self, before: PartId, process: u32, trial: &StartTrial) {
		let Some(next) = trial.next else {
			if !trial.before.argument_list.is_empty() {
				self.tell_program(before, process, &trial.before);
			}
			return;
		};
		drop(self.take_log(next));
		self.rejoin(before, next);
	}

	pub(crate) fn take_log(&mut self, id: PartId) -> PartLog {
		mem::take(self.log(id))
	}

	pub(crate) fn tell_last(&mut self, last: &LastPart) {
		if let Some(entry) = self.entry_mut(last.part)
			&& entry.process == last.process
		{
			entry.end = last.end;
		}
	}

	pub(crate) fn tell_program(&mut self, part: PartId, process: u32, program: &Arc<Program>) {
		if let Some(entry) = self.entry_mut(part)
			&& entry.process == process
			&& !entry.is_started_apart
		{
			entry.program = Arc::clone(program);
		}
	}

	fn without_a_taken_back(&self, part: PartId) -> PartId {
		let mut current = part;
		while let Some(before) = self
			.entry(current)
			.filter(|entry| entry.is_taken_back)
			.and_then(|entry| entry.parent)
		{
			current = before;
		}
		current
	}
}
