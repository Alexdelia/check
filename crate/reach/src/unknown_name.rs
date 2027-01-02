use std::collections::BTreeMap;

use object::{AtomTable, Digest, DigestMap, LinkedProgram, PlacedName, Target, is_mangled};

use crate::atom_graph::AtomGraph;
use crate::name_origin::NameOrigin;
use crate::pulled_input::PulledName;

const TOOL_PREFIX_LIST: [&[u8]; 3] = [b"__llvm_prf", b"__llvm_profile_", b"sancov."];

pub(crate) fn unknown_name<'program>(
	program: &'program LinkedProgram<'program>,
	graph: &AtomGraph<'_>,
	origin: &NameOrigin<'_>,
	pulled_list: &[PulledName<'_>],
) -> Option<&'program [u8]> {
	let name_map = name_map(program);
	let is_unknown = |name: &[u8]| {
		let place_list = name_map.get(name).map_or(&[][..], Vec::as_slice);
		is_undefined(graph, origin, name) && origin.is_unknown(place_list)
	};
	let unknown_list: Vec<&[u8]> = name_map
		.keys()
		.copied()
		.filter(|name| is_unknown(name))
		.collect();
	let held_map: DigestMap<&[u8]> = unknown_list
		.iter()
		.map(|name| (Digest::of(name), *name))
		.collect();
	let pulled = || {
		pulled_list
			.iter()
			.find_map(|pulled| unknown_list.iter().find(|name| pulled.fits(name)).copied())
	};
	let exported = || {
		let mut exported_list = program.exported_list.iter().copied();
		exported_list.find(|name| !is_mangled(name) && is_unknown(name))
	};
	let shown = || {
		let is_shown = |name: &[u8]| {
			name_map
				.get(name)
				.into_iter()
				.flatten()
				.any(|place| is_seen_outside(place))
		};
		let mut shown_list = unknown_list
			.iter()
			.copied()
			.filter(|_| origin.counts_every_name());
		shown_list.find(|name| !is_of_tool(name) && is_shown(name))
	};
	graph
		.table_list()
		.iter()
		.find_map(|table| wanted(table, &held_map))
		.or_else(pulled)
		.or_else(exported)
		.or_else(shown)
}

fn is_of_tool(name: &[u8]) -> bool {
	TOOL_PREFIX_LIST
		.iter()
		.any(|prefix| name.starts_with(prefix))
}

const fn is_seen_outside(place: &PlacedName<'_>) -> bool {
	!place.is_local || place.is_hidden
}

fn is_undefined(graph: &AtomGraph<'_>, origin: &NameOrigin<'_>, name: &[u8]) -> bool {
	!origin.is_shared(name) && graph.defined(Digest::of(name)).is_none()
}

fn name_map<'program>(
	program: &'program LinkedProgram<'program>,
) -> BTreeMap<&'program [u8], Vec<&'program PlacedName<'program>>> {
	let mut found: BTreeMap<&[u8], Vec<&PlacedName<'_>>> = BTreeMap::new();
	for place in program
		.name_list
		.iter()
		.filter(|place| !is_mangled(place.name))
	{
		found.entry(place.name).or_default().push(place);
	}
	found
}

fn wanted<'program>(
	table: &AtomTable,
	held_map: &DigestMap<&'program [u8]>,
) -> Option<&'program [u8]> {
	let known_map: BTreeMap<u32, &[u8]> = (0..)
		.zip(&table.name_list)
		.filter_map(|(at, name)| Some((at, *held_map.get(name)?)))
		.collect();
	if known_map.is_empty() {
		return None;
	}
	table.target_list.iter().find_map(|target| match target {
		Target::Atom(_) => None,
		Target::Name(name) | Target::WeakName(name) => known_map.get(name).copied(),
	})
}
