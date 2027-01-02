use std::collections::BTreeMap;
use std::process;
use std::sync::Arc;

use launcher::ProcessRow;
use rustix::fs::{AtFlags, CWD, StatxFlags, statx};

use crate::watch::child_list::child_list;
use crate::watch::descriptor_table::have_the_same_descriptors;
use crate::watch::image_trail::{Image, ImageTrail};
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::process_kin::ProcessKin;
use crate::watch::program::Program;
use crate::watch::start_seed::start_seed;
use crate::watch::start_trial::{StartOutcome, StartTrial};
use crate::watch::thread_status::{is_first_of_a_namespace, process_of};

const LONGEST_LINE: usize = 64;
const MOST_LOOKS: usize = 8;

#[derive(Debug)]
pub(crate) struct Kinship {
	decides_later: bool,
	process_map: BTreeMap<u32, ProcessKin>,
	thread_map: BTreeMap<u32, Seen>,
	trail: ImageTrail,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Seen {
	inode: u64,
	process: u32,
}

impl Kinship {
	pub(crate) fn begin_trial(&mut self, number: u32, trial: StartTrial, arena: &mut PartArena) {
		if let Some(known) = self.process_map.get_mut(&number)
			&& let Some(other) = known.start_trial.replace(trial)
		{
			arena.take_back_start(known.part, number, &other);
			arena.doubt_start(known.part, known.start_trial.as_ref());
		}
	}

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
		let shares_descriptors =
			starter.is_some() && self.shares_descriptors_with(row.parent, number);
		let (part, program) = self.place(&row, starter, arena);
		self.trail.add(Image::of(&row), part, &program);
		let kin = ProcessKin {
			shares_descriptors,
			..ProcessKin::new(Some(&row), part, program)
		};
		drop(self.process_map.insert(number, kin));
		Some(())
	}

	pub(crate) fn meet_children(&mut self, process: u32, arena: &mut PartArena) {
		for child in child_list(process) {
			let _: Option<()> = self.meet(child, arena, 0);
		}
	}

	pub(crate) fn new(command: u32, decides_later: bool) -> Self {
		let first = ProcessKin::new(
			ProcessRow::of(command).as_ref(),
			PartId::OF_THE_COMMAND,
			Arc::default(),
		);
		Self {
			decides_later,
			process_map: BTreeMap::from([(command, first)]),
			thread_map: BTreeMap::new(),
			trail: ImageTrail::default(),
		}
	}

	pub(crate) fn of(&mut self, process: u32) -> Option<&mut ProcessKin> {
		self.process_map.get_mut(&process)
	}

	fn place(
		&mut self,
		row: &ProcessRow,
		starter: Option<(PartId, Arc<Program>)>,
		arena: &mut PartArena,
	) -> (PartId, Arc<Program>) {
		let image = Image::of(row);
		if let Some((above, program)) = starter {
			self.trail.add(image, above, &program);
			let part = if self.decides_later {
				arena.add_child(above, row.number, Arc::clone(&program))
			} else {
				above
			};
			return (part, program);
		}
		let trail = self.trail.of(image);
		let program = trail.map_or_default(|known| Arc::clone(&known.program));
		let part = arena.add_orphan(image, row.number, Arc::clone(&program));
		(part, program)
	}

	pub(crate) fn process_behind(&mut self, thread: u32, arena: &mut PartArena) -> Option<u32> {
		let inode = inode_of(thread);
		let seen = self.thread_map.get(&thread).copied();
		let process = match seen.filter(|known| inode.is_none_or(|now| now == known.inode)) {
			Some(known) => known.process,
			None => self.process_met(thread, inode, arena)?,
		};
		self.settle_start(process, Some(thread), arena);
		Some(process)
	}

	fn process_met(
		&mut self,
		thread: u32,
		inode: Option<u64>,
		arena: &mut PartArena,
	) -> Option<u32> {
		let process = process_of(thread);
		self.meet(process, arena, 0)?;
		if let Some(known) = inode {
			let seen = Seen {
				inode: known,
				process,
			};
			let _: Option<Seen> = self.thread_map.insert(thread, seen);
		}
		Some(process)
	}

	fn settle_start(&mut self, number: u32, caller: Option<u32>, arena: &mut PartArena) {
		let Some(known) = self.process_map.get_mut(&number) else {
			return;
		};
		let Some(trial) = &known.start_trial else {
			return;
		};
		let Some(now) = ProcessRow::of(number).map(|row| Image::of(&row)) else {
			return;
		};
		match trial.outcome(known.image, now, caller, || start_seed(number)) {
			StartOutcome::Failed => arena.take_back_start(known.part, number, trial),
			StartOutcome::Open => return,
			StartOutcome::Started => self.start(number, now),
			StartOutcome::Unsure => {
				arena.doubt_start(known.part, Some(trial));
				self.start(number, now);
			}
		}
		if let Some(settled) = self.process_map.get_mut(&number) {
			settled.start_trial = None;
		}
	}

	fn shares_descriptors_with(&mut self, parent: u32, child: u32) -> bool {
		let is_shared = have_the_same_descriptors(parent, child);
		if is_shared && let Some(known) = self.process_map.get_mut(&parent) {
			known.shares_descriptors = true;
		}
		is_shared
	}

	fn start(&mut self, number: u32, image: Image) {
		let Some(known) = self.process_map.get_mut(&number) else {
			return;
		};
		let Some(trial) = known.start_trial.take() else {
			return;
		};
		known.image = Some(image);
		known.program = trial.program;
		known.shares_descriptors = false;
		let part = trial.next.unwrap_or(known.part);
		if trial.next.is_some() {
			self.enter(number, part);
		} else {
			self.trail.add(image, part, &known.program);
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
		self.settle_start(parent, None, arena);
		let known = self.process_map.get_mut(&parent)?;
		let adopts_orphans = known
			.adopts_orphans
			.get_or_insert_with(|| is_first_of_a_namespace(parent));
		(!*adopts_orphans).then(|| (known.part, Arc::clone(&known.program)))
	}
}

fn inode_of(number: u32) -> Option<u64> {
	let name = format!("/proc/{number}");
	statx(CWD, name, AtFlags::empty(), StatxFlags::INO)
		.ok()
		.map(|found| found.stx_ino)
}
