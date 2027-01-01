use object::PlacedName;
use once::Key;

use crate::test_support::{Row, archive, program, table};
use crate::{Link, Undecided, program_reach};

const INNER: &str = "_RNvCsaaaaaaaaaaa_4case5inner";
const MAIN: Row = Row::new("main", "main", &[]);
const SHIM: &str = "_RNvCsaaaaaaaaaaa_7___rustc12___rust_alloc";

fn root(
	row: Row,
	member_list: &[&[Row]],
	held_list: &[(&'static str, &'static str)],
) -> Result<Key, Undecided> {
	let program = program(&[&[("main", "main")], held_list].concat());
	let table_list = [table(&[MAIN, row]), archive(member_list)];
	program_reach(&Link::default(), &program, &table_list, None).map(|found| found.root)
}

#[test]
fn allocator_shim_counts_and_a_function_of_a_crate_does_not() {
	let root = |name, content| root(Row::new(name, content, &[]), &[], &[]).unwrap();

	assert_ne!(root(SHIM, "one"), root(SHIM, "two"));
	assert_eq!(root(INNER, "one"), root(INNER, "two"));
}

#[test]
fn name_counts_only_when_the_program_holds_it() {
	let user = Row::new(INNER, "user", &[]);
	let root =
		|content, held_list| root(user, &[&[Row::new("other", content, &[])]], held_list).unwrap();

	assert_eq!(root("one", &[]), root("two", &[]));
	assert_ne!(root("one", &[("other", "one")]), root("one", &[]));
	assert_ne!(
		root("one", &[("other", "one")]),
		root("two", &[("other", "two")])
	);
}

#[test]
fn name_that_the_toolchain_gave_is_told_from_our_own() {
	let member: &[&[Row]] = &[&[Row::new("getenv", "ours", &[])]];
	let user = Row::new(INNER, "user", &[]);

	assert_ne!(
		root(user, member, &[("getenv", "ours")]),
		root(user, member, &[("getenv", "theirs")])
	);
}

#[test]
fn name_that_others_can_newly_ask_for_counts() {
	let root = |is_local_list: &[bool]| {
		let mut program = program(&[("main", "main"), ("other", "other")]);
		let place = program.name_list.pop().unwrap();
		program
			.name_list
			.extend(is_local_list.iter().map(|is_local| PlacedName {
				is_local: *is_local,
				..place
			}));
		let table_list = [
			table(&[MAIN]),
			archive(&[&[Row::new("other", "other", &[])]]),
		];
		program_reach(&Link::default(), &program, &table_list, None)
			.unwrap()
			.root
	};

	assert_ne!(root(&[true]), root(&[true, true]));
	assert_ne!(root(&[true]), root(&[true, false]));
}

#[test]
fn name_with_two_contents_that_the_program_does_not_hold_is_undecided() {
	let member_list: &[&[Row]] = &[
		&[Row::new("extra", "one", &[])],
		&[Row::new("extra", "two", &[])],
	];
	let user = Row::new(INNER, "user", &[]);

	assert_eq!(
		root(user, member_list, &[("extra", "two")]),
		root(user, &member_list[1..], &[("extra", "two")])
	);
	assert_eq!(
		root(user, member_list, &[("extra", "other")]),
		Err(Undecided::Ambiguous("extra".to_owned()))
	);
}
