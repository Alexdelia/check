use std::collections::BTreeMap;
use std::mem;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;

use launcher::{CLONE_FILES, CLONE_PARENT, CLONE_THREAD, ProcessRow};

use crate::unseen::Unseen;
use crate::watch::child_list::child_list;
use crate::watch::halt::Halt;
use crate::watch::image_trail::{Image, ImageTrail};
use crate::watch::known_thread::{KnownThread, ThreadInode};
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::process_kin::ProcessKin;
use crate::watch::program::Program;
use crate::watch::start_seed::start_seed;
use crate::watch::start_trial::{StartOutcome, StartTrial};
use crate::watch::thread_status::{is_first_of_a_namespace, process_of};
use crate::watch::work_end::WorkEnd;

const LONGEST_LINE: usize = 64;
const MOST_LOOKS: usize = 8;
const UNKNOWN_CHILDREN: &str = "the system does not tell which processes it started";

#[derive(Debug)]
pub(crate) struct Kinship {
	decides_later: bool,
	gives_descriptors: bool,
	known_thread: KnownThread,
	process_map: BTreeMap<u32, ProcessKin>,
	trail: ImageTrail,
	work_end: WorkEnd,
}

#[derive(Clone, Debug)]
struct Starter {
	gives_descriptors: bool,
	part: PartId,
	program: Arc<Program>,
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

	pub(crate) fn command_ended(&mut self) {
		self.work_end.command_ended();
	}

	fn conclude(&self, number: u32, known: &ProcessKin, arena: &mut PartArena) {
		if let Some(trial) = &known.start_trial {
			arena.take_back_start(known.part, number, trial);
		}
		arena.tell_last(&self.work_end.last_part(number, known));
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

	pub(crate) fn expect_child(&mut self, starter: u32, flag: u32, arena: &mut PartArena) {
		if flag & CLONE_THREAD != 0 {
			return;
		}
		if flag & CLONE_FILES != 0
			&& let Some(known) = self.process_map.get_mut(&starter)
		{
			known.gives_descriptors = true;
			known.shares_descriptors = true;
			self.gives_descriptors = true;
		}
		if flag & CLONE_PARENT != 0
			&& let Some(row) = ProcessRow::of(starter)
		{
			self.let_adopt(row.parent, arena);
		}
	}

	pub(crate) fn into_trail(mut self, arena: &mut PartArena) -> ImageTrail {
		for (number, known) in mem::take(&mut self.process_map) {
			self.conclude(number, &known, arena);
		}
		self.trail
	}

	fn is_known(&self, row: &ProcessRow) -> bool {
		self.process_map
			.get(&row.number)
			.is_some_and(|known| known.start == row.start)
	}

	fn let_adopt(&mut self, parent: u32, arena: &mut PartArena) {
		if is_outside(parent) || self.meet(parent, arena, 0).is_none() {
			return;
		}
		self.meet_children(parent, arena);
		if let Some(known) = self.process_map.get_mut(&parent) {
			known.adopts_orphans = Some(true);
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
		let shares_descriptors = starter
			.as_ref()
			.map_or(self.gives_descriptors, |known| known.gives_descriptors);
		let (part, program) = self.place(&row, starter, arena);
		self.trail.add(Image::of(&row), part, &program);
		let kin = ProcessKin {
			shares_descriptors,
			..ProcessKin::new(Some(&row), part, program)
		};
		if let Some(former) = self.process_map.insert(number, kin) {
			self.conclude(number, &former, arena);
		}
		Some(())
	}

	pub(crate) fn meet_children(&mut self, process: u32, arena: &mut PartArena) {
		let thread_folder = PathBuf::from(format!("/proc/{process}/task"));
		let Ok(child_set) = child_list(&thread_folder) else {
			let unseen = Unseen::NotFollowed(UNKNOWN_CHILDREN.to_owned());
			return arena.everybody.unseen(unseen);
		};
		for child in child_set {
			let _: Option<()> = self.meet(child, arena, 0);
		}
	}

	pub(crate) fn new(command: u32, decides_later: bool, halt: Halt) -> Self {
		let first = ProcessKin::new(
			ProcessRow::of(command).as_ref(),
			PartId::OF_THE_COMMAND,
			Arc::default(),
		);
		Self {
			decides_later,
			gives_descriptors: false,
			known_thread: KnownThread::default(),
			process_map: BTreeMap::from([(command, first)]),
			trail: ImageTrail::default(),
			work_end: WorkEnd::new(command, halt),
		}
	}

	pub(crate) fn of(&mut self, process: u32) -> Option<&mut ProcessKin> {
		self.process_map.get_mut(&process)
	}

	fn place(
		&mut self,
		row: &ProcessRow,
		starter: Option<Starter>,
		arena: &mut PartArena,
	) -> (PartId, Arc<Program>) {
		let image = Image::of(row);
		if let Some(known) = starter {
			let (above, program) = (known.part, known.program);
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
		let inode = ThreadInode::of(thread);
		let process = match self.known_thread.process(thread, inode) {
			Some(known) => known,
			None => self.process_met(thread, inode, arena)?,
		};
		self.settle_start(process, Some(thread), arena);
		Some(process)
	}

	fn process_met(
		&mut self,
		thread: u32,
		inode: ThreadInode,
		arena: &mut PartArena,
	) -> Option<u32> {
		let process = process_of(thread);
		self.meet(process, arena, 0)?;
		self.known_thread.keep(thread, inode, process);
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

	fn start(&mut self, number: u32, image: Image) {
		let Some(known) = self.process_map.get_mut(&number) else {
			return;
		};
		let Some(trial) = known.start_trial.take() else {
			return;
		};
		known.image = Some(image);
		known.program = trial.program;
		known.gives_descriptors = false;
		known.shares_descriptors = false;
		let part = trial.next.unwrap_or(known.part);
		if trial.next.is_some() {
			self.enter(number, part);
		} else {
			self.trail.add(image, part, &known.program);
		}
	}

	fn starter(&mut self, parent: u32, arena: &mut PartArena, depth: usize) -> Option<Starter> {
		if is_outside(parent) || depth >= LONGEST_LINE {
			return None;
		}
		self.meet(parent, arena, depth.saturating_add(1))?;
		self.settle_start(parent, None, arena);
		let known = self.process_map.get_mut(&parent)?;
		let adopts_orphans = known
			.adopts_orphans
			.get_or_insert_with(|| is_first_of_a_namespace(parent));
		(!*adopts_orphans).then(|| Starter {
			gives_descriptors: known.gives_descriptors,
			part: known.part,
			program: Arc::clone(&known.program),
		})
	}
}

fn is_outside(process: u32) -> bool {
	process <= 1 || process == process::id()
}
