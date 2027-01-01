use std::sync::Arc;

use object::{AtomTable, Binding, Digest, DigestMap, LinkedProgram, PlacedName, Print, Target};

use crate::c_library::needed_digest;

const MOST_PAIR: usize = 4096;

#[derive(Debug)]
pub(crate) struct HeldName<'program> {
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
	fn fit(&self, print: Option<&Print>, place_list: &[&PlacedName<'_>]) -> Option<bool> {
		let Some(known) = print else {
			return Some(false);
		};
		place_list
			.iter()
			.filter(|place| self.program.holds(known, place.address))
			.map(|place| place.size == known.size)
			.max()
	}

	pub(crate) const fn has_name_table(&self) -> bool {
		self.program.has_name_table
	}

	pub(crate) fn holding(&self, name: Digest, print_list: &[Option<&Print>]) -> Holding {
		if !self.program.has_name_table {
			return Holding::Unknown;
		}
		let known = self.place_map.get(&name).map_or(&[][..], Vec::as_slice);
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
		let mut found: Vec<(usize, bool)> = print_list
			.iter()
			.enumerate()
			.filter_map(|(position, print)| Some((position, self.fit(*print, &place_list)?)))
			.collect();
		if found.iter().any(|(_, is_exact)| *is_exact) {
			found.retain(|(_, is_exact)| *is_exact);
		}
		if found.is_empty() {
			Holding::Foreign
		} else {
			Holding::Held(found.into_iter().map(|(position, _)| position).collect())
		}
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
		Self { place_map, program }
	}

	pub(crate) fn place_count(&self, name: Digest) -> PlaceCount {
		let place_list = self.place_map.get(&name).map_or(&[][..], Vec::as_slice);
		let local = place_list.iter().filter(|place| place.is_local).count();
		PlaceCount {
			local,
			shared: place_list.len().saturating_sub(local),
		}
	}
}
