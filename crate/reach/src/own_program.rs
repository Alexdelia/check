use std::collections::BTreeSet;

use object::{Digest, LinkedProgram, is_mangled};

use crate::Undecided;
use crate::atom_graph::{AtomGraph, Edge};
use crate::held_name::Holding;
use crate::start_name::MAIN;

pub(crate) fn own_program(
	graph: &AtomGraph<'_>,
	program: &LinkedProgram<'_>,
) -> Result<(), Undecided> {
	let name = Digest::of(MAIN);
	let print_list = graph.print_list(name);
	let is_held = match graph.held().holding(name, &print_list) {
		Holding::Absent | Holding::Foreign => print_list.is_empty(),
		Holding::Held(_) | Holding::Unknown => true,
	};
	if is_held && (!program.has_name_table || holds_what_main_calls(graph, program)) {
		Ok(())
	} else {
		Err(Undecided::OtherProgram)
	}
}

fn holds_what_main_calls(graph: &AtomGraph<'_>, program: &LinkedProgram<'_>) -> bool {
	let mut call_list: Vec<Vec<&[u8]>> = graph
		.defined(Digest::of(MAIN))
		.into_iter()
		.flat_map(|main| graph.edge_list(main))
		.filter_map(|edge| match edge {
			Edge::Leaf(_) => None,
			Edge::Node(node) => mangled_list(graph, node),
		})
		.collect();
	let wanted_set: BTreeSet<&[u8]> = call_list.iter().flatten().copied().collect();
	let held_set: BTreeSet<&[u8]> = program
		.name_list
		.iter()
		.map(|place| place.name)
		.filter(|name| wanted_set.contains(name))
		.collect();
	call_list.retain(|name_list| !name_list.iter().any(|name| held_set.contains(name)));
	call_list.is_empty()
}

fn mangled_list<'table>(graph: &AtomGraph<'table>, node: u32) -> Option<Vec<&'table [u8]>> {
	let (table, atom, _) = graph.atom(node)?;
	let name_list: Vec<&[u8]> = table
		.definition_of(atom)
		.iter()
		.map(|definition| table.text(definition.name))
		.filter(|name| is_mangled(name))
		.collect();
	(!name_list.is_empty()).then_some(name_list)
}
