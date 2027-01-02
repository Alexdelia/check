use std::collections::{BTreeMap, BTreeSet};
use std::process;
use std::sync::Arc;

use launcher::ProcessRow;
use rustix::fs::{AtFlags, CWD, StatxFlags, statx};

use crate::watch::child_list::child_list;
use crate::watch::image_trail::{Image, ImageTrail};
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::program::Program;
use crate::watch::thread_status::process_of;

const LONGEST_LINE: usize = 64;
const MOST_LOOKS: usize = 8;

#[derive(Debug)]
pub(crate) struct Kinship {
	decides_later: bool,
	process_map: BTreeMap<u32, Process>,
	thread_map: BTreeMap<u32, Seen>,
	trail: ImageTrail,
}

#[derive(Clone, Debug)]
pub(crate) struct Process {
	pub image: Option<Image>,
	pub listing_set: BTreeSet<i32>,
	pub parent: u32,
	pub part: PartId,
	pub program: Arc<Program>,
	pub start: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Seen {
	inode: u64,
	process: u32,
}

impl Kinship {
	pub(crate) fn enter(&mut self, number: u32, part: PartId) {
		let Some(known) = self.process_map.get_mut(&number) else {
			return;
		};
		known.part = part;
		known.listing_set.clear();
		if let Some(image) = known.image {
			self.trail.add(image, part, &known.program);
		}
	}

	pub(crate) fn enter_session(&mut self, number: u32) {
		if let Some(known) = self.process_map.get_mut(&number)
			&& let Some(image) = &mut known.image
		{
			image.session = number;
			self.trail.add(*image, known.part, &known.program);
		}
	}

	pub(crate) fn into_trail(self) -> ImageTrail {
		self.trail
	}

	fn is_known(&self, row: &ProcessRow) -> bool {
		self.process_map
			.get(&row.number)
			.is_some_and(|known| known.start == row.start)
	}

	fn look_at_image(&mut self, number: u32) {
		if let Some(known) = self.process_map.get_mut(&number)
			&& known.image.is_none()
			&& let Some(row) = ProcessRow::of(number)
		{
			let image = Image::of(&row);
			known.image = Some(image);
			self.trail.add(image, known.part, &known.program);
		}
	}

	fn meet(&mut self, number: u32, arena: &mut PartArena, depth: usize) -> Option<()> {
		let mut row = ProcessRow::of(number)?;
		if self.is_known(&row) {
			return Some(());
		}
		let mut starter = None;
		for _ in 0..MOST_LOOKS {
			starter = self.starter(row.parent, arena, depth);
			let now = ProcessRow::of(number)?;
			let is_same = now.parent == row.parent;
			row = now;
			if is_same {
				break;
			}
			starter = None;
		}
		let image = Image::of(&row);
		let (part, program) = if let Some((above, program)) = starter {
			self.trail.add(image, above, &program);
			let part = if self.decides_later {
				arena.add_child(above, number, Arc::clone(&program))
			} else {
				above
			};
			(part, program)
		} else {
			let trail = self.trail.of(image);
			let program = trail.map_or_default(|known| Arc::clone(&known.program));
			let part = arena.add_orphan(image, number, Arc::clone(&program));
			(part, program)
		};
		self.trail.add(image, part, &program);
		drop(self.process_map.insert(
			number,
			Process {
				image: Some(image),
				listing_set: BTreeSet::new(),
				parent: row.parent,
				part,
				program,
				start: row.start,
			},
		));
		Some(())
	}

	pub(crate) fn meet_children(&mut self, process: u32, arena: &mut PartArena) {
		for child in child_list(process) {
			let _: Option<()> = self.meet(child, arena, 0);
		}
	}

	pub(crate) fn new(command: u32, decides_later: bool) -> Self {
		let row = ProcessRow::of(command);
		let first = Process {
			image: None,
			listing_set: BTreeSet::new(),
			parent: row.map_or(0, |known| known.parent),
			part: PartId::OF_THE_COMMAND,
			program: Arc::default(),
			start: row.map_or(0, |known| known.start),
		};
		Self {
			decides_later,
			process_map: BTreeMap::from([(command, first)]),
			thread_map: BTreeMap::new(),
			trail: ImageTrail::default(),
		}
	}

	pub(crate) fn of(&mut self, process: u32) -> Option<&mut Process> {
		self.process_map.get_mut(&process)
	}

	pub(crate) fn process_behind(&mut self, thread: u32, arena: &mut PartArena) -> Option<u32> {
		let inode = inode_of(thread);
		let seen = self.thread_map.get(&thread).copied();
		if let Some(known) = seen.filter(|known| inode.is_none_or(|now| now == known.inode)) {
			self.look_at_image(known.process);
			return Some(known.process);
		}
		let process = process_of(thread);
		self.meet(process, arena, 0)?;
		self.look_at_image(process);
		let _: Option<Seen> = self.thread_map.insert(
			thread,
			Seen {
				inode: inode?,
				process,
			},
		);
		Some(process)
	}

	pub(crate) fn start(&mut self, number: u32, program: &Arc<Program>) {
		if let Some(known) = self.process_map.get_mut(&number) {
			known.image = None;
			known.program = Arc::clone(program);
		}
	}

	fn starter(
		&mut self,
		parent: u32,
		arena: &mut PartArena,
		depth: usize,
	) -> Option<(PartId, Arc<Program>)> {
		if parent <= 1 || parent == process::id() || depth >= LONGEST_LINE {
			return None;
		}
		self.meet(parent, arena, depth.saturating_add(1))?;
		let known = self.process_map.get(&parent)?;
		Some((known.part, Arc::clone(&known.program)))
	}
}

fn inode_of(number: u32) -> Option<u64> {
	let name = format!("/proc/{number}");
	statx(CWD, name, AtFlags::empty(), StatxFlags::INO)
		.ok()
		.map(|found| found.stx_ino)
}
