use std::sync::Arc;

use object::{Atom, AtomTable, Binding, Digest, LinkedProgram, Target};

use crate::Undecided;
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::test_support::{Row, digest, reach_in};

fn reach(row_list: &[Row], name: &str) -> Digest {
	reach_in(row_list, name, &[]).unwrap()
}

#[test]
fn name_of_a_defined_target_is_silent_and_its_content_counts() {
	let start = Row::new("start", "body", &["near"]);
	let renamed = Row::new("start", "body", &["other"]);
	let near = Row::new("near", "leaf", &[]);
	let before = reach(&[start, near], "start");

	assert_eq!(
		reach(
			&[
				renamed,
				Row {
					name: "other",
					..near
				}
			],
			"start"
		),
		before
	);
	assert_ne!(
		reach(
			&[
				start,
				Row {
					content: "changed",
					..near
				}
			],
			"start"
		),
		before
	);
}

#[test]
fn undefined_target_is_told_by_its_name() {
	assert_ne!(
		reach(&[Row::new("start", "body", &["read"])], "start"),
		reach(&[Row::new("start", "body", &["write"])], "start")
	);
}

#[test]
fn ring_is_one_content_whatever_its_order_and_names() {
	let even = Row::new("even", "even", &["odd"]);
	let odd = Row::new("odd", "odd", &["even", "leaf"]);
	let leaf = Row::new("leaf", "leaf", &[]);
	let before = reach(&[even, odd, leaf], "even");

	assert_eq!(reach(&[leaf, odd, even], "even"), before);
	assert_eq!(
		reach(
			&[
				Row::new("even", "even", &["renamed"]),
				Row {
					name: "renamed",
					..odd
				},
				leaf
			],
			"even"
		),
		before
	);
	assert_ne!(
		reach(
			&[
				even,
				odd,
				Row {
					content: "new",
					..leaf
				}
			],
			"even"
		),
		before
	);
	assert_ne!(reach(&[even, odd, leaf], "odd"), before);
}

#[test]
fn call_moved_inside_a_ring_is_seen() {
	let row_list = |target_list| {
		[
			Row::new("one", "same", target_list),
			Row::new("two", "two", &["one"]),
			Row::new("three", "three", &["one"]),
		]
	};

	assert_ne!(
		reach(&row_list(&["two", "three"]), "one"),
		reach(&row_list(&["three", "two"]), "one")
	);
}

#[test]
fn equal_members_of_a_ring_are_told_apart_by_what_they_reach() {
	let row_list = |first: &'static [&'static str]| {
		[
			Row::new("one", "same", first),
			Row::new("two", "same", &["three"]),
			Row::new("three", "same", &["four"]),
			Row::new("four", "last", &["one"]),
		]
	};

	assert_ne!(
		reach(&row_list(&["two"]), "one"),
		reach(&row_list(&["three"]), "one")
	);
}

#[test]
fn long_chain_and_large_ring_end() {
	const COUNT: usize = 20_000;
	let mut found = AtomTable::default();
	for atom in 0..COUNT {
		found.atom_list.push(Atom::default());
		let next = u32::try_from(atom.strict_add(1).strict_rem(COUNT)).unwrap();
		found.target_list.push(Target::Atom(next));
		found
			.target_end_list
			.push(u32::try_from(atom.strict_add(1)).unwrap());
	}
	let table_list = [Arc::new(found)];
	let program = LinkedProgram::default();
	let graph = AtomGraph::new(&table_list, &program).unwrap();
	let mut fold = Fold::new(&graph, Vec::new()).unwrap();

	assert_eq!(fold.reach(0), fold.reach(7));
}

#[test]
fn every_definition_counts_when_the_program_holds_none() {
	let start = Row::new("start", "body", &["shared"]);
	let shared = |content| Row {
		binding: Binding::Weak,
		..Row::new("shared", content, &[])
	};
	let before = reach(&[start, shared("one"), shared("one")], "start");

	assert_eq!(reach(&[start, shared("one")], "start"), before);
	assert_ne!(
		reach(&[start, shared("one"), shared("two")], "start"),
		before
	);
	assert_ne!(
		reach(&[start, shared("one"), shared("two")], "start"),
		reach(&[start, shared("two"), shared("one")], "start")
	);
}

#[test]
fn place_in_a_long_ring_counts() {
	const COUNT: u32 = 300;
	let mut found = AtomTable::default();
	for atom in 0..COUNT {
		let next = atom.strict_add(1);
		found.atom_list.push(Atom {
			own: digest(if next == COUNT { "last" } else { "same" }),
			..Atom::default()
		});
		found.target_list.push(Target::Atom(next.strict_rem(COUNT)));
		found.target_end_list.push(next);
	}
	let table_list = [Arc::new(found)];
	let program = LinkedProgram::default();
	let graph = AtomGraph::new(&table_list, &program).unwrap();
	let mut fold = Fold::new(&graph, Vec::new()).unwrap();

	assert_ne!(fold.reach(10), fold.reach(11));
}

#[test]
fn definition_that_the_program_holds_is_the_one_that_counts() {
	let start = Row::new("start", "body", &["shared"]);
	let shared = |content| Row::new("shared", content, &[]);
	let row_list = [start, shared("one"), shared("two")];
	let held = |content| reach_in(&row_list, "start", &[("shared", content)]);

	assert_eq!(
		held("one"),
		reach_in(&row_list[..2], "start", &[("shared", "one")])
	);
	assert_ne!(held("one"), held("two"));
	let longer = [start, shared("one"), shared("one more")];
	assert_eq!(
		reach_in(&longer, "start", &[("shared", "one more")]),
		reach_in(&[start, longer[2]], "start", &[("shared", "one more")])
	);
	assert_eq!(
		held("other"),
		Err(Undecided::Ambiguous("shared".to_owned()))
	);
}

#[test]
fn equal_definitions_that_reach_different_functions_are_undecided() {
	let start = Row::new("start", "body", &["shared"]);
	let shared = |target_list| Row::new("shared", "same", target_list);
	let near = Row::new("near", "near", &[]);
	let far = Row::new("far", "far", &["shared"]);
	let held = |row_list: &[Row]| reach_in(row_list, "start", &[("shared", "same")]);
	let told = Err(Undecided::Ambiguous("shared".to_owned()));

	assert_eq!(
		held(&[start, shared(&["near"]), shared(&["far"]), near, far]),
		told
	);
	assert_eq!(held(&[start, shared(&["near"]), shared(&[]), near]), told);
	assert_ne!(
		held(&[start, shared(&["near"]), shared(&["near"]), near]),
		told
	);
}
