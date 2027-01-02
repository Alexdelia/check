use crate::number::{index, small};
use crate::{AimTarget, AtomTable, Digest, LinkedProgram, PlacedName, Print};

const JUMP_SECTION_LIST: [&[u8]; 2] = [b".iplt", b".plt"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AimState {
	Fails,
	Holds,
	Unknown,
}

#[derive(Debug)]
pub struct HeldAim<'program> {
	place_list: Vec<(u64, u32)>,
	program: &'program LinkedProgram<'program>,
}

impl<'program> HeldAim<'program> {
	fn holds_name(&self, address: u64, name: Option<Digest>) -> AimState {
		let Some(section) = self
			.program
			.section_at(address)
			.filter(|section| address < section.address.saturating_add(section.size))
		else {
			return AimState::Unknown;
		};
		if JUMP_SECTION_LIST
			.iter()
			.any(|prefix| section.name.starts_with(prefix))
		{
			return AimState::Unknown;
		}
		let is_held = self
			.name_list(address)
			.any(|place| Some(Digest::of(place.name)) == name);
		told(is_held)
	}

	fn name_list(&self, address: u64) -> impl Iterator<Item = &PlacedName<'program>> {
		let first = self
			.place_list
			.partition_point(|(known, _)| *known < address);
		self.place_list
			.iter()
			.skip(first)
			.take_while(move |(known, _)| *known == address)
			.filter_map(|(_, at)| self.program.name_list.get(index(*at)))
	}

	#[must_use]
	pub fn new(program: &'program LinkedProgram<'program>) -> Self {
		let mut place_list: Vec<(u64, u32)> = program
			.name_list
			.iter()
			.enumerate()
			.filter_map(|(at, place)| Some((place.address, small(at).ok()?)))
			.collect();
		place_list.sort_unstable();
		Self {
			place_list,
			program,
		}
	}

	#[must_use]
	pub fn state(&self, table: &AtomTable, print: &Print, address: u64) -> AimState {
		let mut found = AimState::Unknown;
		for aim in &print.aim_list {
			let Some(target) = self.program.aimed(aim, address) else {
				return AimState::Fails;
			};
			let state = match aim.target {
				AimTarget::Name(name) => self.holds_name(target, table.name(name)),
				AimTarget::Print(at) => told(
					table
						.print(Some(at))
						.is_some_and(|aimed| self.program.holds(aimed, target)),
				),
			};
			match state {
				AimState::Fails => return AimState::Fails,
				AimState::Holds => found = AimState::Holds,
				AimState::Unknown => {}
			}
		}
		found
	}
}

const fn told(is_held: bool) -> AimState {
	if is_held {
		AimState::Holds
	} else {
		AimState::Fails
	}
}
