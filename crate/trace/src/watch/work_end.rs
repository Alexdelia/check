use crate::watch::halt::Halt;
use crate::watch::living_set::LivingSet;
use crate::watch::part_arena::{LastPart, PartEnd};
use crate::watch::process_kin::ProcessKin;

#[derive(Debug)]
pub(crate) struct WorkEnd {
	command: u32,
	halt: Halt,
	left_set: Option<LivingSet>,
}

impl WorkEnd {
	pub(crate) fn command_ended(&mut self) {
		let _: &mut LivingSet = self.left_set.get_or_insert_with(LivingSet::now);
	}

	pub(crate) fn last_part(&self, process: u32, known: &ProcessKin) -> LastPart {
		let was_left = |left: &LivingSet| left.holds(process, known.start);
		LastPart {
			end: PartEnd {
				is_open: self.halt.found_at_work(process, known.start),
				was_at_work: self
					.left_set
					.as_ref()
					.is_some_and(|left| process == self.command || was_left(left)),
			},
			part: known.part,
			process,
		}
	}

	pub(crate) const fn new(command: u32, halt: Halt) -> Self {
		Self {
			command,
			halt,
			left_set: None,
		}
	}
}
