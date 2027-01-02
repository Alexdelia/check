use std::collections::BTreeSet;
use std::iter;
use std::mem;
use std::sync::Arc;

use crate::part_log::PartLog;
use crate::socket_key::SocketKey;
use crate::watch::image_trail::Image;
use crate::watch::program::Program;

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
	pub is_apart: bool,
	pub is_started_apart: bool,
	pub log: PartLog,
	pub orphan: Option<Orphan>,
	pub parent: Option<PartId>,
	pub process: u32,
	pub program: Arc<Program>,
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
		let Some(entry) = self.entry_mut(before) else {
			return PartId::OF_EVERYBODY;
		};
		entry.is_apart = true;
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

	pub(crate) fn socket_set_known_to(&self, id: PartId) -> BTreeSet<SocketKey> {
		let has_visited = self
			.entry(id)
			.is_some_and(|entry| entry.log.run_log().has_visited());
		if !has_visited {
			return BTreeSet::new();
		}
		iter::successors(self.entry(id), |entry| {
			self.entry(self.home(entry.before.or(entry.parent)?))
		})
		.flat_map(|entry| entry.log.run_log().own_key_set())
		.cloned()
		.collect()
	}

	pub(crate) fn take_log(&mut self, id: PartId) -> PartLog {
		mem::take(self.log(id))
	}

	pub(crate) fn tell_program(&mut self, part: PartId, process: u32, program: &Arc<Program>) {
		if let Some(entry) = self.entry_mut(part)
			&& entry.process == process
			&& !entry.is_started_apart
		{
			entry.program = Arc::clone(program);
		}
	}
}
