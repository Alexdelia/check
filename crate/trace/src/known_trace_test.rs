use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Access, RecordedInput};

fn record(sandbox: &Sandbox, list: &[(&str, Access)]) -> RecordedInput {
	let path_list: Vec<(PathBuf, Access)> = list
		.iter()
		.map(|(name, access)| (sandbox.path(name), *access))
		.collect();
	sandbox
		.with_place(|place| RecordedInput::of_path_list(&path_list, place))
		.unwrap()
}

#[test]
fn known_paths_make_the_record_a_trace_makes() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.write("folder/b", "1");
	sandbox.link("a", "link");
	let list = [
		("a", Access::Read),
		("folder", Access::List),
		("link", Access::Stat),
		("none", Access::Absent),
	];
	assert_eq!(record(&sandbox, &list), sandbox.record(&list));
}

#[test]
fn path_that_is_not_there_is_absent() {
	let sandbox = Sandbox::new();
	sandbox.link("nothing", "link");
	let recorded = record(&sandbox, &[("gone", Access::Read), ("link", Access::Read)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("gone".to_owned(), Access::Absent),
			("link".to_owned(), Access::Stat),
			("nothing".to_owned(), Access::Absent),
		]
	);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("gone", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("gone"));
	sandbox.remove("gone");
	sandbox.write("nothing", "");
	assert!(sandbox.difference(&recorded).is_some());
}

#[test]
fn path_without_a_start_lies_below_the_root() {
	let sandbox = Sandbox::new();
	sandbox.write("src/a", "1");
	let path_list = [(PathBuf::from("src/a"), Access::Read)];
	let recorded = sandbox
		.with_place(|place| RecordedInput::of_path_list(&path_list, place))
		.unwrap();
	assert_eq!(recorded, record(&sandbox, &[("src/a", Access::Read)]));
	sandbox.write("src/a", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("src/a"));
}

#[test]
fn path_named_twice_counts_by_its_strongest_use() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	for list in [
		[("a", Access::Read), ("a", Access::Stat)],
		[("a", Access::Stat), ("a", Access::Read)],
	] {
		assert_eq!(
			sandbox.stored_list(&record(&sandbox, &list)),
			[("a".to_owned(), Access::Read)]
		);
	}
}
