use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use object::AtomTable;
use once::{Key, KeyEncoder};

use crate::test_support::{Row, archive, table};
use crate::{Link, LinkInput, program_reach};

const CRATE_NAME: &str = "_RNvCsaaaaaaaaaaa_4case5inner";
const USER_NAME: &str = "_RNvCsaaaaaaaaaaa_4case4user";

fn archive_input() -> LinkInput {
	LinkInput::Archive(PathBuf::from("libpart.a"))
}

fn linked(input_list: Vec<LinkInput>) -> Link {
	let mut link = Link {
		input_list,
		..Link::default()
	};
	let known = KeyEncoder::new("test", 1).key();
	let _: Option<Key> = link.content_map.insert(PathBuf::from("libs.so"), known);
	link
}

fn object_input() -> LinkInput {
	LinkInput::Object(PathBuf::from("case.o"))
}

fn root(link: &Link, target_list: &'static [&str], library_list: &[Arc<AtomTable>]) -> Key {
	let user = Row::new(USER_NAME, "user", target_list);
	let object = table(&[Row::new("main", "main", &[]), user]);
	let table_list = [&[object], library_list].concat();
	program_reach(link, &table_list, None).unwrap().root
}

fn shared_input() -> LinkInput {
	LinkInput::Shared(PathBuf::from("libs.so"))
}

fn unfound(name: &str, place_list: Vec<usize>) -> Link {
	Link {
		argument_list: vec![OsString::from(format!("-l{name}"))],
		place_list,
		unfound_list: vec![OsString::from(name)],
		..linked(vec![object_input(), archive_input()])
	}
}

#[test]
fn name_that_a_shared_library_may_answer_counts_with_who_asks_for_it() {
	let library = archive(&[&[
		Row::new("level", "level", &[]),
		Row::new("extra", "extra", &[]),
	]]);
	let is_changed = |link: &Link| {
		let library_list = [Arc::clone(&library)];
		root(link, &["level"], &library_list) != root(link, &["level", "extra"], &library_list)
	};

	assert!(is_changed(&linked(vec![
		object_input(),
		shared_input(),
		archive_input()
	])));
	assert!(is_changed(&unfound("s", vec![1])));
	assert!(!is_changed(&unfound("c", vec![2])));
	assert!(!is_changed(&linked(vec![object_input(), archive_input()])));
	assert!(!is_changed(&linked(vec![
		object_input(),
		archive_input(),
		shared_input()
	])));
}

#[test]
fn member_that_only_a_doubtful_one_asked_for_counts() {
	let library = [archive(&[
		&[Row::new("level", "level", &["deep"])],
		&[Row::new("deep", "deep", &[])],
	])];
	let link = linked(vec![object_input(), shared_input(), archive_input()]);

	assert_ne!(
		root(&link, &["level"], &library),
		root(&link, &["level", "deep"], &library)
	);
}

#[test]
fn name_asked_for_before_and_not_only_after_a_shared_library_counts() {
	let library_list = [
		archive(&[&[Row::new(CRATE_NAME, "inner", &["level"])]]),
		archive(&[&[Row::new("level", "level", &[])]]),
	];
	let is_changed = |input_list| {
		let link = linked(input_list);
		root(&link, &[CRATE_NAME], &library_list)
			!= root(&link, &[CRATE_NAME, "level"], &library_list)
	};

	assert!(is_changed(vec![
		object_input(),
		shared_input(),
		archive_input(),
		archive_input()
	]));
}

#[test]
fn member_that_a_crate_name_takes_is_in_no_doubt() {
	let library = [archive(&[&[
		Row::new(CRATE_NAME, "inner", &[]),
		Row::new("extra", "extra", &[]),
	]])];
	let link = linked(vec![object_input(), shared_input(), archive_input()]);

	assert_eq!(
		root(&link, &[CRATE_NAME], &library),
		root(&link, &[CRATE_NAME, "extra"], &library)
	);
}
