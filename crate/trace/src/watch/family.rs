use crate::action::Action;
use crate::first_use::FirstUse;
use crate::part::Part;
use crate::part_log::PartLog;
use crate::path_use::Moment;
use crate::watch::finding::Finding;
use crate::watch::kinship::Kinship;
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::part_call::PartCall;
use crate::watch::part_list::part_list;

#[derive(Debug)]
pub(crate) struct Family {
	arena: PartArena,
	kinship: Kinship,
}

impl Family {
	pub(crate) fn divided(&mut self, process: u32) -> Option<PartId> {
		let before = self.kinship.of(process)?.part;
		let next = self.arena.add_after(before);
		self.kinship.enter(process, next);
		Some(next)
	}

	pub(crate) fn home_of(&mut self, process: u32, call: &mut PartCall) -> Vec<PartId> {
		let start = call.start.take();
		let Some(known) = self.kinship.of(process) else {
			return vec![PartId::OF_EVERYBODY];
		};
		call.count_listing(&mut known.listing_set);
		let before = known.part;
		if call.begins_a_session() {
			self.kinship.enter_session(process);
		}
		let Some(started) = start else {
			return vec![before];
		};
		self.kinship.start(process, &started.program);
		if !started.is_apart {
			self.arena.tell_program(before, process, &started.program);
			return vec![before];
		}
		let next = self.arena.add_start(before, process, started.program);
		self.kinship.enter(process, next);
		vec![before, next]
	}

	pub(crate) fn into_part_list(self) -> Vec<Part> {
		part_list(self.arena, &self.kinship.into_trail())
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

	pub(crate) fn new(command: u32, decides_later: bool) -> Self {
		Self {
			arena: PartArena::new(command),
			kinship: Kinship::new(command, decides_later),
		}
	}

	pub(crate) fn process_behind(&mut self, thread: u32) -> Option<u32> {
		self.kinship.process_behind(thread, &mut self.arena)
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
