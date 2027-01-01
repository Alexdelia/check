use std::ffi::OsString;
use std::sync::Arc;

use once::Key;

use crate::test_support::{Row, archive, table};
use crate::{Link, program_reach};

const MAIN: Row = Row::new("main", "main", &[]);
const SHIM: &str = "_RNvCsaaaaaaaaaaa_7___rustc12___rust_alloc";

fn root(row: Row) -> Key {
	program_reach(&Link::default(), &[table(&[MAIN, row])], None)
		.unwrap()
		.root
}

#[test]
fn allocator_shim_counts_and_a_function_of_a_crate_does_not() {
	let inner = "_RNvCsaaaaaaaaaaa_4case5inner";

	assert_ne!(
		root(Row::new(SHIM, "one", &[])),
		root(Row::new(SHIM, "two", &[]))
	);
	assert_eq!(
		root(Row::new(inner, "one", &[])),
		root(Row::new(inner, "two", &[]))
	);
}

#[test]
fn member_that_is_newly_taken_counts_when_others_can_ask_for_its_names() {
	let library = archive(&[&[Row::new("other", "other", &[])]]);
	let root = |argument: &str, target_list| {
		let user = Row::new("_RNvCsaaaaaaaaaaa_4case4user", "user", target_list);
		let link = Link {
			argument_list: vec![OsString::from(argument)],
			..Link::default()
		};
		program_reach(&link, &[table(&[MAIN, user]), Arc::clone(&library)], None)
			.unwrap()
			.root
	};

	for argument in ["-m64", "-rdynamic", "--export-dynamic", "-E"] {
		assert_ne!(
			root(argument, &[]),
			root(argument, &["other"]),
			"{argument}"
		);
	}
}

#[test]
fn member_with_names_of_a_crate_only_leaves_the_root_equal() {
	let inner = "_RNvCsaaaaaaaaaaa_4case5inner";
	let library = archive(&[&[Row::new(inner, "inner", &[])]]);
	let root = |target_list| {
		let user = Row::new("_RNvCsaaaaaaaaaaa_4case4user", "user", target_list);
		let table_list = [table(&[MAIN, user]), Arc::clone(&library)];
		program_reach(&Link::default(), &table_list, None)
			.unwrap()
			.root
	};

	assert_eq!(root(&[]), root(&["_RNvCsaaaaaaaaaaa_4case5inner"]));
}

#[test]
fn member_that_was_asked_for_too_late_counts_when_newly_taken() {
	let before = archive(&[&[
		Row::new("getenv", "getenv", &[]),
		Row::new("extra", "extra", &[]),
	]]);
	let after = archive(&[&[Row::new("late", "late", &["getenv"])]]);
	let root = |target_list| {
		let user = Row::new("_RNvCsaaaaaaaaaaa_4case4user", "user", target_list);
		let table_list = [
			table(&[MAIN, user]),
			Arc::clone(&before),
			Arc::clone(&after),
		];
		program_reach(&Link::default(), &table_list, None)
			.unwrap()
			.root
	};

	assert_ne!(root(&["late"]), root(&["late", "extra"]));
}
