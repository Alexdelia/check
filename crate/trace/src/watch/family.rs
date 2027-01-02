use std::iter;
use std::sync::Arc;

use crate::action::Action;
use crate::first_use::FirstUse;
use crate::part_log::PartLog;
use crate::path_use::Moment;
use crate::watch::document_trial::DocumentTrial;
use crate::watch::finding::Finding;
use crate::watch::halt::Halt;
use crate::watch::kinship::Kinship;
use crate::watch::noted_call::Start;
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::part_call::PartCall;
use crate::watch::part_list::{PartedRun, parted_run};
use crate::watch::start_trial::StartTrial;

#[derive(Debug)]
pub(crate) struct Family {
	arena: PartArena,
	halt: Halt,
	kinship: Kinship,
}

impl Family {
	fn begin(&mut self, started: Start, process: u32, before: PartId, thread: u32) -> Vec<PartId> {
		let program = started.program;
		let Some(known) = self.arena.entry(before) else {
			return vec![before];
		};
		let earlier = Arc::clone(&known.program);
		let next = (started.is_apart && !self.has_halted())
			.then(|| self.arena.add_start(before, process, Arc::clone(&program)));
		if next.is_none() {
			self.arena.tell_program(before, process, &program);
		}
		let trial = StartTrial {
			before: earlier,
			next,
			program,
			seed: started.seed,
			thread,
		};
		self.kinship.begin_trial(process, trial, &mut self.arena);
		iter::once(before).chain(next).collect()
	}

	pub(crate) fn command_ended(&mut self) {
		self.kinship.command_ended();
	}

	pub(crate) fn divided(&mut self, process: u32) -> Option<DocumentTrial> {
		let before = self.kinship.of(process)?.part;
		let next = self.arena.add_after(before);
		self.kinship.enter(process, next);
		Some(DocumentTrial {
			before,
			next,
			process,
		})
	}

	pub(crate) fn expect_child(&mut self, thread: u32, flag: u32) {
		if let Some(process) = self.process_behind(thread) {
			self.kinship.expect_child(process, flag, &mut self.arena);
		}
	}

	pub(crate) fn has_halted(&self) -> bool {
		self.halt.is_told()
	}

	pub(crate) fn home_of(&mut self, process: u32, call: &mut PartCall) -> Vec<PartId> {
		let start = call.start.take();
		let Some(known) = self.kinship.of(process) else {
			return vec![PartId::OF_EVERYBODY];
		};
		call.count_listing(&mut known.listing_set);
		let part = known.part;
		if call.adopts_orphans() {
			known.adopts_orphans = Some(true);
		}
		if known.shares_descriptors {
			call.write_what_it_opened(&mut self.arena.everybody);
		}
		if call.begins_a_session() {
			self.kinship.enter_session(process);
		}
		match start {
			Some(started) => self.begin(started, process, part, call.one.thread),
			None => vec![part],
		}
	}

	pub(crate) fn into_parted_run(mut self) -> PartedRun {
		let trail = self.kinship.into_trail(&mut self.arena);
		parted_run(self.arena, &trail)
	}

	pub(crate) fn kin_of(&mut self, thread: u32) -> Option<(u32, u32)> {
		let process = self.process_behind(thread)?;
		Some((process, self.kinship.of(process)?.parent))
	}

	pub(crate) fn log(&mut self, part: PartId) -> &mut PartLog {
		self.arena.log(part)
	}

	pub(crate) fn met_children_of(&mut self, thread: u32) -> Option<u32> {
		let process = self.process_behind(thread)?;
		self.kinship.meet_children(process, &mut self.arena);
		Some(process)
	}

	pub(crate) fn new(command: u32, decides_later: bool, halt: Halt) -> Self {
		Self {
			arena: PartArena::new(command),
			halt: halt.clone(),
			kinship: Kinship::new(command, decides_later, halt),
		}
	}

	pub(crate) fn process_behind(&mut self, thread: u32) -> Option<u32> {
		self.kinship.process_behind(thread, &mut self.arena)
	}

	pub(crate) fn take_back(&mut self, trial: &DocumentTrial) -> PartId {
		self.arena.rejoin(trial.before, trial.next);
		if let Some(known) = self.kinship.of(trial.process)
			&& known.part == trial.next
		{
			known.part = trial.before;
		}
		trial.before
	}

	pub(crate) fn tell_what_reaches_everybody(&mut self, call: &PartCall) {
		for finding in call.finding_list.iter() {
			if let Finding::HandedOver(path, stamp) = finding {
				let everybody = &mut self.arena.everybody;
				everybody.first_used(path.clone(), FirstUse::of_file(*stamp), call.line);
				let read = Action::note(path.clone(), Moment::Read, true);
				everybody.done(read, call.line, &[]);
			}
			if let Finding::OtherView(name) = finding {
				self.arena.everybody.unseen(Finding::unseen_behind(name));
			}
		}
	}
}
