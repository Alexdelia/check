use object::Digest;

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::test_support::{Row, digest, program, table};

pub(crate) fn reach_in(
	row_list: &[Row],
	name: &str,
	held_list: &[(&'static str, &'static str)],
) -> Result<Digest, Undecided> {
	let table_list: Vec<_> = row_list.iter().map(|row| table(&[*row])).collect();
	let program = program(held_list);
	let graph = AtomGraph::new(&table_list, &program)?;
	let start = graph.defined(digest(name)).unwrap();
	Fold::new(&graph, Vec::new())?.reach(start)
}
