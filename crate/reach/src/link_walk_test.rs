use std::sync::Arc;

use object::{AtomTable, Digest};

use crate::atom_graph::AtomGraph;
use crate::link_walk::Linker;
use crate::test_support::{Row, archive, table};

fn order(linker: Linker, table_list: &[Arc<AtomTable>]) -> Vec<&'static str> {
	let graph = AtomGraph::new(table_list).unwrap();
	let mut found: Vec<_> = ["start", "one", "two", "three", "four"]
		.into_iter()
		.filter_map(|name| {
			let node = graph.defined(Digest::of(name.as_bytes()))?;
			Some((graph.rank(linker, node)?, name))
		})
		.collect();
	found.sort_unstable();
	found.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn members_are_taken_in_the_order_of_each_linker() {
	let start = table(&[Row::new("start", "start", &["four"])]);
	let library = archive(&[
		&[Row::new("one", "one", &[])],
		&[Row::new("two", "two", &["three"])],
		&[Row::new("three", "three", &[])],
		&[Row::new("four", "four", &["two", "one"])],
	]);
	let table_list = [start, library];

	assert_eq!(
		order(Linker::Lld, &table_list),
		["start", "four", "two", "three", "one"]
	);
	assert_eq!(
		order(Linker::Gnu, &table_list),
		["start", "four", "one", "two", "three"]
	);
}

#[test]
fn name_of_a_later_object_stops_no_archive() {
	let table_list = [
		table(&[Row::new("start", "start", &["one"])]),
		table(&[Row::new("one", "one", &["two"])]),
		archive(&[&[Row::new("two", "two", &[])]]),
	];

	for linker in [Linker::Gnu, Linker::Lld] {
		assert_eq!(order(linker, &table_list), ["start", "one", "two"]);
	}
}

#[test]
fn member_behind_the_current_one_waits_for_the_next_pass_of_gnu_ld() {
	let table_list = [
		table(&[Row::new("start", "start", &["two"])]),
		archive(&[
			&[Row::new("one", "one", &[])],
			&[Row::new("two", "two", &["three", "one"])],
			&[Row::new("three", "three", &[])],
		]),
	];

	assert_eq!(
		order(Linker::Gnu, &table_list),
		["start", "two", "three", "one"]
	);
	assert_eq!(
		order(Linker::Lld, &table_list),
		["start", "two", "one", "three"]
	);
}
