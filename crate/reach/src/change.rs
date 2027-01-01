use std::collections::VecDeque;

use object::{Digest, Encoder, Target, screen_path, without_crate_hash};
use once::Key;

use crate::ProgramReach;
use crate::atom_graph::{AtomGraph, Edge};
use crate::harness::Harness;
use crate::number::index;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EarlierProgram {
	pub mark_list: Vec<u64>,
	pub whole: Key,
}

struct Reached {
	cause_list: Vec<Option<u32>>,
	is_seen_list: Vec<bool>,
}

fn cause_list(
	graph: &AtomGraph<'_>,
	harness_list: &[Harness],
	earlier: &EarlierProgram,
) -> Vec<Option<u32>> {
	let count = graph.node_count();
	let name_list = name_list(graph);
	let mark_list = node_mark_list(graph);
	let from_list = from_list(graph);
	let mut reached = Reached {
		cause_list: vec![None; count],
		is_seen_list: vec![false; count],
	};
	for node in wall_node_list(harness_list) {
		set(&mut reached.is_seen_list, node, true);
	}
	let mut queue = VecDeque::new();
	for (node, mark) in (0..).zip(&mark_list) {
		if earlier.mark_list.binary_search(mark).is_err()
			&& reached.is_seen_list.get(index(node)) == Some(&false)
		{
			let is_named = name_list.get(index(node)).copied().flatten().is_some();
			set(&mut reached.is_seen_list, node, true);
			set(&mut reached.cause_list, node, is_named.then_some(node));
			queue.push_back(node);
		}
	}
	while let Some(node) = queue.pop_front() {
		let known = reached.cause_list.get(index(node)).copied().flatten();
		let is_named = name_list.get(index(node)).copied().flatten().is_some();
		let cause = known.or_else(|| is_named.then_some(node));
		set(&mut reached.cause_list, node, cause);
		for from in from_list.get(index(node)).into_iter().flatten() {
			if reached.cause_list.get(index(*from)) == Some(&None) {
				set(&mut reached.cause_list, *from, cause);
			}
			if reached.is_seen_list.get(index(*from)) == Some(&false) {
				set(&mut reached.is_seen_list, *from, true);
				queue.push_back(*from);
			}
		}
	}
	reached.cause_list
}

pub(crate) fn explain(
	graph: &AtomGraph<'_>,
	harness_list: &[Harness],
	reach: &mut ProgramReach,
	earlier: &EarlierProgram,
) {
	reach.earlier = Some(earlier.whole);
	if reach.whole == earlier.whole {
		return;
	}
	let cause_list = cause_list(graph, harness_list, earlier);
	for descriptor in harness_list
		.iter()
		.flat_map(|harness| &harness.descriptor_list)
	{
		let cause = cause_list
			.get(index(descriptor.node))
			.copied()
			.flatten()
			.and_then(|node| told_name(graph, node));
		for name in &descriptor.name_list {
			if let Some(test) = reach.test_map.get_mut(name) {
				test.cause.clone_from(&cause);
			}
		}
	}
}

fn from_list(graph: &AtomGraph<'_>) -> Vec<Vec<u32>> {
	let mut found = vec![Vec::new(); graph.node_count()];
	for (node, _) in (0..).zip(0..graph.node_count()) {
		for edge in graph.edge_list(node) {
			if let Edge::Node(target) = edge
				&& let Some(from_list) = found.get_mut(index(target))
			{
				from_list.push(node);
			}
		}
	}
	found
}

pub(crate) fn mark_list(graph: &AtomGraph<'_>) -> Vec<u64> {
	let mut found = node_mark_list(graph);
	found.sort_unstable();
	found.dedup();
	found
}

fn name_list(graph: &AtomGraph<'_>) -> Vec<Option<Digest>> {
	let mut found = vec![None; graph.node_count()];
	for (at, table) in graph.table_list().iter().enumerate() {
		for definition in &table.definition_list {
			if let Some(place) = graph
				.node(at, definition.atom)
				.and_then(|node| found.get_mut(index(node)))
			{
				*place = place.or_else(|| table.name(definition.name));
			}
		}
	}
	found
}

fn node_mark_list(graph: &AtomGraph<'_>) -> Vec<u64> {
	let name_list = name_list(graph);
	let mut encoder = Encoder::default();
	let mut found = Vec::with_capacity(name_list.len());
	for (at, table) in graph.table_list().iter().enumerate() {
		for (atom, known) in (0..).zip(&table.atom_list) {
			encoder.restart("mark");
			encoder.push_digest(known.own);
			for target in table.target_list(atom) {
				let name = match *target {
					Target::Atom(inner) => graph
						.node(at, inner)
						.and_then(|node| name_list.get(index(node)).copied().flatten()),
					Target::Name(name) | Target::WeakName(name) => table.name(name),
				};
				encoder.push_digest(name.unwrap_or_default());
			}
			found.push(encoder.digest().short());
		}
	}
	found
}

fn told_name(graph: &AtomGraph<'_>, node: u32) -> Option<String> {
	let (table, atom, _) = graph.atom(node)?;
	let definition = table.definition_of(atom).first()?;
	let name = table.text(definition.name);
	Some(
		screen_path(name)
			.unwrap_or_else(|| String::from_utf8_lossy(&without_crate_hash(name)).into_owned()),
	)
}

fn wall_node_list(harness_list: &[Harness]) -> impl Iterator<Item = u32> {
	harness_list.iter().flat_map(|harness| {
		harness
			.descriptor_list
			.iter()
			.map(|descriptor| descriptor.node)
			.chain([harness.node])
	})
}

fn set<Item>(list: &mut [Item], node: u32, value: Item) {
	if let Some(place) = list.get_mut(index(node)) {
		*place = value;
	}
}
