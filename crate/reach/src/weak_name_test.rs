use object::LinkedProgram;

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::test_support::{Row, program, reach_in, table};

#[test]
fn weak_reference_counts_whether_the_program_holds_the_name() {
	let start = Row::new("start", "body", &["?extra"]);
	let extra = Row::new("extra", "extra", &[]);
	let held_list = [("extra", "extra")];
	let twice_list = [held_list[0]; 2];
	let found = |row_list: &[Row], held| reach_in(row_list, "start", held).unwrap();

	assert_ne!(
		found(&[start, extra], &[]),
		found(&[start, extra], &held_list)
	);
	assert_ne!(
		found(&[start, extra], &held_list),
		found(&[start, extra], &twice_list)
	);
	assert_ne!(found(&[start], &[]), found(&[start], &held_list));
	assert_ne!(
		found(&[start], &held_list),
		found(&[start, extra], &held_list)
	);
}

#[test]
fn weak_reference_counts_every_hidden_name_beside_a_static_one() {
	let table_list = [table(&[Row::new("start", "body", &["?extra"])])];
	let reach = |count: usize| {
		let mut program = program(&vec![("extra", "extra"); count]);
		for place in &mut program.name_list {
			place.is_local = true;
		}
		let graph = AtomGraph::new(&table_list, &program).unwrap();
		Fold::new(&graph, Vec::new()).unwrap().reach(0).unwrap()
	};

	assert_ne!(reach(1), reach(2));
}

#[test]
fn weak_reference_to_a_name_of_nobody_counts_with_the_shared_libraries() {
	let table_list = [table(&[Row::new("start", "body", &["?extra"])])];
	let reach = |needed_list: &[&'static str]| {
		let program = LinkedProgram {
			needed_list: needed_list.iter().map(|name| name.as_bytes()).collect(),
			..program(&[])
		};
		let graph = AtomGraph::new(&table_list, &program).unwrap();
		Fold::new(&graph, Vec::new()).unwrap().reach(0).unwrap()
	};

	assert_ne!(reach(&["libc.so.6"]), reach(&["libm.so.6", "libc.so.6"]));
}

#[test]
fn weak_reference_without_names_in_the_program_is_undecided() {
	let table_list = [table(&[Row::new("start", "body", &["?extra"])])];
	let program = LinkedProgram::default();

	assert_eq!(
		AtomGraph::new(&table_list, &program).err(),
		Some(Undecided::NoNameTable)
	);
}
