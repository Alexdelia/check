use std::collections::BTreeMap;

use object::{Anchor, Digest, DigestMap, Part, PartRole, PlacedName};

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::held_name::HeldName;
use crate::table_print::TablePrint;

const MOST_NAMESAKE: usize = 256;

pub(crate) struct AnchorMap<'graph> {
	held: &'graph HeldName<'graph>,
	named_map: DigestMap<Vec<Found<'graph>>>,
	nameless_list: Vec<Found<'graph>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Found<'graph> {
	pub anchor: Anchor,
	pub node: u32,
	pub part: Part,
	pub print: Option<TablePrint<'graph>>,
	pub section: Digest,
}

pub(crate) type NameMap<'graph> = BTreeMap<u64, Vec<&'graph PlacedName<'graph>>>;

impl<'graph> AnchorMap<'graph> {
	pub(crate) fn candidate_list(
		&self,
		address: u64,
		name_list: &[&PlacedName<'_>],
	) -> Result<Vec<Found<'graph>>, Undecided> {
		if name_list.is_empty() {
			return self.without_name(address);
		}
		let mut found = Vec::new();
		let mut has_namesake = false;
		for place in name_list {
			let namesake_list = self
				.named_map
				.get(&Digest::of(place.name))
				.map_or(&[][..], Vec::as_slice);
			if namesake_list.len() > MOST_NAMESAKE {
				return Err(ambiguous(place.name));
			}
			has_namesake |= !namesake_list.is_empty();
			let file = place.file.map(Digest::of);
			let held_list: Vec<Found<'_>> = namesake_list
				.iter()
				.filter(|known| self.holds(known, address))
				.copied()
				.collect();
			let in_file = |known: &Found<'_>| is_of_file(known.anchor.file, file);
			let is_any_in_file = held_list.iter().any(in_file);
			found.extend(
				held_list
					.into_iter()
					.filter(|known| !is_any_in_file || in_file(known)),
			);
		}
		if found.is_empty() {
			found = self.held_list(&self.nameless_list, address)?;
		}
		if found.is_empty() && has_namesake {
			return Err(ambiguous(name_list.first().map_or(&[], |place| place.name)));
		}
		Ok(found)
	}

	fn held_list(
		&self,
		known_list: &[Found<'graph>],
		address: u64,
	) -> Result<Vec<Found<'graph>>, Undecided> {
		if known_list.len() > MOST_NAMESAKE {
			return Err(ambiguous(&[]));
		}
		Ok(known_list
			.iter()
			.filter(|known| self.holds(known, address))
			.copied()
			.collect())
	}

	fn holds(&self, known: &Found<'_>, address: u64) -> bool {
		known
			.print
			.is_none_or(|print| self.held.fits(print, address))
	}

	pub(crate) fn new(
		graph: &'graph AtomGraph<'graph>,
		is_wanted: impl Fn(&Part, Digest) -> bool,
	) -> Result<Self, Undecided> {
		let mut found = Self {
			held: graph.held(),
			named_map: DigestMap::default(),
			nameless_list: Vec::new(),
		};
		for (at, table) in graph.table_list().iter().enumerate() {
			for anchor in &table.anchor_list {
				let part = usize::try_from(anchor.part)
					.ok()
					.and_then(|place| table.part_list.get(place))
					.ok_or(Undecided::TooLarge)?;
				let section = table.name(part.section).unwrap_or_default();
				if !is_wanted(part, section) {
					continue;
				}
				let known = Found {
					anchor: *anchor,
					node: graph.node(at, part.atom).ok_or(Undecided::TooLarge)?,
					part: *part,
					print: TablePrint::new(table, anchor.print),
					section,
				};
				match anchor.name.and_then(|name| table.name(name)) {
					None => found.nameless_list.push(known),
					Some(name) => found.named_map.entry(name).or_default().push(known),
				}
			}
		}
		Ok(found)
	}

	fn without_name(&self, address: u64) -> Result<Vec<Found<'graph>>, Undecided> {
		let known_list: Vec<Found<'_>> = self
			.named_map
			.values()
			.flatten()
			.chain(&self.nameless_list)
			.copied()
			.collect();
		let found = self.held_list(&known_list, address)?;
		if found.is_empty() && !known_list.is_empty() {
			return Err(Undecided::NoNameTable);
		}
		Ok(found)
	}
}

pub(crate) fn ambiguous(name: &[u8]) -> Undecided {
	Undecided::Ambiguous(String::from_utf8_lossy(name).into_owned())
}

pub(crate) fn is_start(part: &Part) -> bool {
	part.role == PartRole::Start
}

pub(crate) fn same(
	candidate_list: &[Found<'_>],
	fold: &mut Fold<'_, '_>,
	name: &[u8],
) -> Result<Option<Digest>, Undecided> {
	let mut known = None;
	for candidate in candidate_list {
		let next = fold.reach(candidate.node)?;
		if known.is_some_and(|reach| reach != next) {
			return Err(ambiguous(name));
		}
		known = Some(next);
	}
	Ok(known)
}

fn is_of_file(anchor: Option<Digest>, place: Option<Digest>) -> bool {
	anchor
		.zip(place)
		.is_none_or(|(known, found)| known == found)
}
