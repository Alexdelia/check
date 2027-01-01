use std::collections::{BTreeMap, BTreeSet};

use object::{AtomTable, Digest, DigestMap, LinkedProgram, Target};

use crate::atom_graph::AtomGraph;
use crate::compiler_name::is_of_compiler;

pub(crate) fn unknown_name<'program>(
	program: &LinkedProgram<'program>,
	graph: &AtomGraph<'_>,
	pulled_list: &[&[u8]],
) -> Option<&'program [u8]> {
	let shared_set = shared_set(program);
	let is_unknown = |name: &[u8]| {
		!is_of_compiler(name)
			&& !shared_set.contains(name)
			&& graph.defined(Digest::of(name)).is_none()
	};
	let held_map: DigestMap<&[u8]> = program
		.name_list
		.iter()
		.map(|place| place.name)
		.filter(|name| is_unknown(name))
		.map(|name| (Digest::of(name), name))
		.collect();
	let pulled = || {
		pulled_list
			.iter()
			.find_map(|name| held_map.get(&Digest::of(name)).copied())
	};
	let exported = || {
		program
			.exported_list
			.iter()
			.copied()
			.find(|name| is_unknown(name))
	};
	graph
		.table_list()
		.iter()
		.find_map(|table| wanted(table, &held_map))
		.or_else(pulled)
		.or_else(exported)
}

fn shared_set<'program>(program: &LinkedProgram<'program>) -> BTreeSet<&'program [u8]> {
	let adopted_set: BTreeSet<&[u8]> = program.adopted_list.iter().copied().collect();
	let address_set: BTreeSet<u64> = program
		.name_list
		.iter()
		.filter(|place| adopted_set.contains(place.name))
		.map(|place| place.address)
		.collect();
	program
		.name_list
		.iter()
		.filter(|place| address_set.contains(&place.address))
		.map(|place| place.name)
		.chain(program.imported_set.iter().copied())
		.chain(adopted_set.iter().copied())
		.collect()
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
