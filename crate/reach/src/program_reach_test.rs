use std::ffi::OsString;
use std::sync::Arc;

use object::AtomTable;

use crate::test_support::{Row, program as program_of, table};
use crate::{
	EarlierProgram, FlagMap, Link, ProgramReach, ReachGraph, Undecided, line_place, program_reach,
};

const MAIN: Row = Row::new("main", "main", &[]);
const NEAR: &str = "_RNvCsaaaaaaaaaaa_4case4near";
const TWIN: &str = "_RNvCsbbbbbbbbbbb_4case4near";

const fn flagged(row: Row) -> Row {
	Row {
		is_flagged: true,
		..row
	}
}

fn flag_map(name_list: &[&str]) -> FlagMap {
	FlagMap {
		name_list: name_list
			.iter()
			.map(|name| vec![name.as_bytes().to_vec()])
			.collect(),
	}
}

fn with_flag(row_list: &[Row], name_list: &[&str]) -> Result<ProgramReach, Undecided> {
	program_reach(
		&Link::default(),
		&program_of(&[("main", "main")]),
		&[table(row_list)],
		Some(&flag_map(name_list)),
	)
}

#[test]
fn entry_hash_stops_at_a_function_with_a_flag() {
	let start = flagged(Row::new("start", "start", &["plain"]));
	let plain = Row::new("plain", "plain", &[NEAR]);
	let entry = |near, middle| {
		let last = flagged(Row::new(NEAR, near, &[]));
		let row_list = [
			MAIN,
			start,
			Row {
				content: middle,
				..plain
			},
			last,
		];
		with_flag(&row_list, &["start", NEAR]).unwrap().entry_list
	};
	let before = entry("near", "plain");
	let far = entry("changed", "plain");
	let middle = entry("near", "changed");

	assert_eq!(before[1].label, "_RNvC4case4near");
	assert_eq!(far[0], before[0]);
	assert_ne!(far[1].hash, before[1].hash);
	assert_ne!(middle[0].hash, before[0].hash);
}

#[test]
fn name_with_two_contents_is_told_by_its_content() {
	let start = flagged(Row::new("start", "start", &[NEAR]));
	let other = flagged(Row::new("start", "start", &[TWIN]));
	let near = flagged(Row::new(NEAR, "one", &[]));
	let twin = flagged(Row::new(TWIN, "two", &[]));
	let entry = |row_list: &[Row]| with_flag(row_list, &["start"]).unwrap().entry_list;

	assert_ne!(
		entry(&[MAIN, start, near, twin]),
		entry(&[MAIN, other, near, twin])
	);
	let same = Row {
		content: "one",
		..twin
	};
	assert_eq!(
		entry(&[MAIN, start, near, same]),
		entry(&[MAIN, other, near, same])
	);
}

#[test]
fn unknown_entry_missing_start_and_rewiring_are_undecided() {
	let table_list: [Arc<AtomTable>; 1] = [table(&[Row::new("part", "part", &[])])];
	let link = Link {
		argument_list: vec![OsString::from("--wrap=malloc")],
		..Link::default()
	};
	let program = program_of(&[("main", "main")]);
	let told = |found: Result<ProgramReach, Undecided>| found.unwrap_err().to_string();

	assert_eq!(
		told(with_flag(&[MAIN], &["gone"])),
		"no linked file defines `gone`"
	);
	assert_eq!(
		told(program_reach(&Link::default(), &program, &table_list, None)),
		"the program has no `main`"
	);
	assert_eq!(
		told(program_reach(&link, &program, &table_list, None)),
		"the linker argument `--wrap=malloc` can exchange functions"
	);
	assert_eq!(
		told(program_reach(
			&Link::default(),
			&program_of(&[]),
			&[table(&[MAIN])],
			None
		)),
		"the program is not the one of this link"
	);
	assert_eq!(Undecided::TooLarge.to_string(), "the program is too large");
}

#[test]
fn unchanged_program_has_no_cause() {
	let table_list = [table(&[MAIN])];
	let link = Link::default();
	let program = program_of(&[("main", "main")]);
	let graph = ReachGraph::new(&link, &program, &table_list).unwrap();
	let mut found = graph.program_reach(None).unwrap();
	let earlier = EarlierProgram {
		mark_list: graph.mark_list(),
		whole: found.whole,
	};
	graph.explain(&mut found, &earlier);

	assert_eq!(found.earlier, Some(found.whole));
	assert!(found.test_map.is_empty());
}

#[test]
fn line_is_found_only_when_it_stands_once() {
	let sample = |content: Vec<u8>| object::Sample {
		atom: 0,
		content,
		rest: object::Digest::default(),
		text_list: Vec::new(),
	};
	let line: Vec<u8> = [4_u64, 1, 4, 9]
		.iter()
		.flat_map(|number| number.to_le_bytes())
		.collect();
	let once = [vec![0; 8], line.clone()].concat();

	assert_eq!(
		line_place(&sample(once.clone()), &[4, 1, 4, 9]),
		Some(8..40)
	);
	assert_eq!(line_place(&sample(once), &[5, 1, 5, 9]), None);
	assert_eq!(
		line_place(&sample([line.clone(), line].concat()), &[4, 1, 4, 9]),
		None
	);
}
