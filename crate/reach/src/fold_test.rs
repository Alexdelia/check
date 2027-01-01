use std::sync::Arc;

use object::{Atom, AtomTable, Binding, Digest, Target};

use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::test_support::{Row, archive, digest, table};

fn reach(row_list: &[Row], name: &str) -> Digest {
	let table_list: Vec<_> = row_list.iter().map(|row| table(&[*row])).collect();
	reach_from(&table_list, name)
}

fn reach_from(table_list: &[Arc<AtomTable>], name: &str) -> Digest {
	let graph = AtomGraph::new(table_list).unwrap();
	let start = graph.defined(digest(name)).unwrap();
	Fold::new(&graph, Vec::new()).unwrap().reach(start).unwrap()
}

fn reach_of(table_list: &[Arc<AtomTable>]) -> Digest {
	reach_from(table_list, "start")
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
	let graph = AtomGraph::new(&table_list).unwrap();
	let mut fold = Fold::new(&graph, Vec::new()).unwrap();

	assert_eq!(fold.reach(0), fold.reach(7));
}

#[test]
fn every_definition_of_a_name_counts() {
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
fn weak_reference_counts_whether_its_member_is_taken() {
	let start = |target_list| table(&[Row::new("start", "body", target_list)]);
	let user = |target_list| table(&[Row::new("user", "user", target_list)]);
	let extra = Row::new("extra", "extra", &[]);
	let other = Row::new("other", "other", &[]);
	let weak = |target_list| {
		reach_of(&[
			start(&["?extra"]),
			user(target_list),
			archive(&[&[extra, other]]),
		])
	};

	assert_ne!(weak(&[]), weak(&["other"]));
	assert_eq!(weak(&["other"]), weak(&["extra"]));
	assert_ne!(
		reach_of(&[start(&["?gone"]), user(&[])]),
		reach_of(&[start(&["?gone"]), user(&["gone"])])
	);
}

#[test]
fn weak_reference_to_a_function_of_an_object_always_finds_it() {
	let start = Row::new("start", "body", &["?extra"]);
	let extra = Row::new("extra", "extra", &[]);
	let user = Row::new("user", "user", &["extra"]);

	assert_eq!(
		reach(&[start, extra], "start"),
		reach(&[start, extra, user], "start")
	);
	assert_ne!(reach(&[start], "start"), reach(&[start, extra], "start"));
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
	let graph = AtomGraph::new(&table_list).unwrap();
	let mut fold = Fold::new(&graph, Vec::new()).unwrap();

	assert_ne!(fold.reach(10), fold.reach(11));
}

#[test]
fn strength_of_each_definition_counts() {
	let start = Row::new("start", "body", &["shared"]);
	let strong = |content| Row::new("shared", content, &[]);
	let weak = |content| Row {
		binding: Binding::Weak,
		..strong(content)
	};

	assert_ne!(
		reach(&[start, weak("one"), strong("two")], "start"),
		reach(&[start, strong("one"), weak("two")], "start")
	);
}
