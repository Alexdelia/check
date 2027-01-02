use std::sync::Arc;

use object::{
	AimState, AtomTable, Binding, Digest, DigestMap, HeldAim, LinkedProgram, PlacedName, Target,
};

use crate::c_library::needed_digest;
use crate::table_print::TablePrint;

const MOST_PAIR: usize = 4096;

#[derive(Debug)]
pub(crate) struct HeldName<'program> {
	aim: HeldAim<'program>,
	place_map: DigestMap<Vec<&'program PlacedName<'program>>>,
	program: &'program LinkedProgram<'program>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Holding {
	Absent,
	Foreign,
	Held(Vec<usize>),
	Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlaceCount {
	pub local: usize,
	pub shared: usize,
}

impl<'program> HeldName<'program> {
	fn best_state(&self, known: TablePrint<'_>, place_list: &[&PlacedName<'_>]) -> AimState {
		let state_list: Vec<AimState> = place_list
			.iter()
			.filter(|place| self.program.holds(known.print, place.address))
			.map(|place| self.aim.state(known.table, known.print, place.address))
			.collect();
		[AimState::Holds, AimState::Unknown]
			.into_iter()
			.find(|state| state_list.contains(state))
			.unwrap_or(AimState::Fails)
	}

	pub(crate) fn fits(&self, known: TablePrint<'_>, address: u64) -> bool {
		self.program.holds(known.print, address)
			&& self.aim.state(known.table, known.print, address) != AimState::Fails
	}

	pub(crate) const fn has_name_table(&self) -> bool {
		self.program.has_name_table
	}

	pub(crate) fn holding(&self, name: Digest, print_list: &[Option<TablePrint<'_>>]) -> Holding {
		if !self.program.has_name_table {
			return Holding::Unknown;
		}
		let Some(known) = self.place_map.get(&name) else {
			return Holding::Unknown;
		};
		if known.is_empty() {
			return Holding::Absent;
		}
		let is_shared = known.iter().any(|place| !place.is_local);
		let place_list: Vec<&PlacedName<'_>> = known
			.iter()
			.copied()
			.filter(|place| !(is_shared && place.is_local))
			.collect();
		if place_list.len().saturating_mul(print_list.len()) > MOST_PAIR {
			return Holding::Unknown;
		}
		let mut found: Vec<(usize, TablePrint<'_>)> = print_list
			.iter()
			.enumerate()
			.filter_map(|(position, print)| Some((position, (*print)?)))
			.filter(|(_, print)| {
				place_list
					.iter()
					.any(|place| self.program.holds(print.print, place.address))
			})
			.collect();
		keep_best(&mut found, |print| self.is_exact(print, &place_list));
		self.keep_aimed(&mut found, &place_list);
		if found.is_empty() {
			Holding::Foreign
		} else {
			Holding::Held(found.into_iter().map(|(position, _)| position).collect())
		}
	}

	fn is_exact(&self, known: TablePrint<'_>, place_list: &[&PlacedName<'_>]) -> bool {
		place_list.iter().any(|place| {
			place.size == known.print.size && self.program.holds(known.print, place.address)
		})
	}

	fn keep_aimed(&self, found: &mut Vec<(usize, TablePrint<'_>)>, place_list: &[&PlacedName<'_>]) {
		let state_list: Vec<AimState> = found
			.iter()
			.map(|(_, print)| self.best_state(*print, place_list))
			.collect();
		let is_kept = |state: AimState| {
			if state_list.contains(&AimState::Holds) {
				state == AimState::Holds
			} else {
				state_list.contains(&AimState::Unknown)
			}
		};
		let mut waiting = state_list.iter();
		found.retain(|_| waiting.next().is_some_and(|state| is_kept(*state)));
	}

	pub(crate) fn needed(&self) -> Digest {
		needed_digest(self.program)
	}

	pub(crate) fn new(
		table_list: &[Arc<AtomTable>],
		program: &'program LinkedProgram<'program>,
		several_list: impl Iterator<Item = Digest>,
	) -> Self {
		let mut place_map: DigestMap<Vec<&PlacedName<'_>>> =
			several_list.map(|name| (name, Vec::new())).collect();
		for table in table_list {
			let defined_list = table
				.definition_list
				.iter()
				.filter(|definition| {
					definition.print.is_some() && definition.binding != Binding::Local
				})
				.map(|definition| definition.name);
			let weak_list = table.target_list.iter().filter_map(|target| match *target {
				Target::WeakName(name) => Some(name),
				Target::Atom(_) | Target::Name(_) => None,
			});
			for name in defined_list.chain(weak_list) {
				if let Some(digest) = table.name(name) {
					let _: &mut Vec<_> = place_map.entry(digest).or_default();
				}
			}
		}
		for place in &program.name_list {
			if let Some(list) = place_map.get_mut(&Digest::of(place.name)) {
				list.push(place);
			}
		}
		Self {
			aim: HeldAim::new(program),
			place_map,
			program,
		}
	}

	pub(crate) fn place_count(&self, name: Digest) -> PlaceCount {
		let place_list = self.place_list(name);
		let local = place_list.iter().filter(|place| place.is_local).count();
		PlaceCount {
			local,
			shared: place_list.len().saturating_sub(local),
		}
	}

	pub(crate) fn place_list(&self, name: Digest) -> &[&'program PlacedName<'program>] {
		self.place_map.get(&name).map_or(&[], Vec::as_slice)
	}
}

fn keep_best<'table>(
	found: &mut Vec<(usize, TablePrint<'table>)>,
	is_better: impl Fn(TablePrint<'table>) -> bool,
) {
	if found.len() < 2 {
		return;
	}
	let better_list: Vec<_> = found
		.iter()
		.copied()
		.filter(|(_, print)| is_better(*print))
		.collect();
	if !better_list.is_empty() {
		*found = better_list;
	}
}
