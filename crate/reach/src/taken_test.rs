use std::sync::Arc;

use object::AtomTable;

use crate::atom_graph::AtomGraph;
use crate::test_support::{Row, archive, table};

const BOTH: u8 = 3;
const NAME: Row = Row::new("name", "name", &[]);
const ORDERED: u8 = 2;
const REMEMBERING: u8 = 1;
const USER: Row = Row::new("user", "user", &["name"]);

fn way_list(table_list: &[Arc<AtomTable>]) -> Vec<u8> {
	let graph = AtomGraph::new(table_list).unwrap();
	(0..)
		.map_while(|node| graph.atom(node).map(|_| graph.way(node)))
		.collect()
}

#[test]
fn member_is_taken_only_when_a_taken_one_wants_it() {
	let next = Row::new("other", "other", &["far"]);
	let far = Row::new("far", "far", &[]);
	let alone = Row::new("alone", "alone", &["lost"]);
	let lost = Row::new("lost", "lost", &[]);
	let library = archive(&[&[far], &[lost], &[alone], &[next]]);

	assert_eq!(
		way_list(&[
			table(&[Row::new("start", "start", &["other"])]),
			Arc::clone(&library)
		]),
		[BOTH, BOTH, 0, 0, BOTH]
	);
	assert_eq!(
		way_list(&[table(&[Row::new("start", "start", &["?other"])]), library]),
		[BOTH, 0, 0, 0, 0]
	);
}

#[test]
fn name_of_an_object_takes_no_member() {
	let library = archive(&[&[NAME]]);

	assert_eq!(
		way_list(&[table(&[USER, NAME]), Arc::clone(&library)]),
		[BOTH, BOTH, 0]
	);
	assert_eq!(way_list(&[library, table(&[USER, NAME])]), [0, BOTH, BOTH]);
}

#[test]
fn name_in_two_archives_is_taken_as_each_linker_does() {
	let start = Row::new("start", "start", &["user"]);
	let before = archive(&[&[NAME]]);
	let user = archive(&[&[USER]]);
	let after = archive(&[&[NAME]]);

	assert_eq!(
		way_list(&[
			table(&[start]),
			Arc::clone(&before),
			Arc::clone(&user),
			after
		]),
		[BOTH, REMEMBERING, BOTH, ORDERED]
	);
	assert_eq!(
		way_list(&[table(&[start]), before, user]),
		[BOTH, REMEMBERING, BOTH]
	);
}

#[test]
fn second_member_with_the_same_name_is_not_taken() {
	let library = archive(&[&[NAME], &[NAME]]);

	assert_eq!(way_list(&[table(&[USER]), library]), [BOTH, BOTH, 0]);
}
