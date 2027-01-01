use std::path::{Path, PathBuf};

use crate::binary_list::{BinaryList, Program};
use crate::cargo_message::Artifact;
use crate::test_support::{listing, sample_binary};
use crate::workspace::Package;

fn sample() -> BinaryList {
	BinaryList::from_json(listing(Path::new("/w")).as_bytes()).unwrap()
}

#[test]
fn listing_of_nextest_is_read() {
	let list = sample();
	assert_eq!(list.triple, "x86_64-unknown-linux-gnu");
	assert_eq!(
		list.library_directory,
		Some(PathBuf::from("/w/toolchain/lib"))
	);
	assert_eq!(
		list.object_list(),
		["one-1", "two-1", "run-1", "two"].map(|name| Path::new("/w/target/debug").join(name))
	);
	assert_eq!(BinaryList::from_json(b"{}"), None);
}

#[test]
fn target_platform_wins_over_the_host() {
	let json = listing(Path::new("/w")).replace(
		r#""targets":[]"#,
		r#""targets":[{"platform":{"triple":"aarch64-unknown-linux-gnu"}}]"#,
	);
	assert_eq!(
		BinaryList::from_json(json.as_bytes()).unwrap().triple,
		"aarch64-unknown-linux-gnu"
	);
}

#[test]
fn only_an_integration_test_uses_the_programs_of_its_package() {
	let list = sample();
	let count = |id: &str| list.used_program_list(&sample_binary(id), &[]).len();
	assert_eq!(
		[count("one"), count("two::bin/two"), count("two::run")],
		[0, 0, 1]
	);
}

#[test]
fn integration_test_uses_the_programs_and_examples_of_its_dependencies() {
	let artifact = |package: &str, example: Option<&str>| Artifact {
		example: example.map(PathBuf::from),
		package: package.to_owned(),
		..Artifact::default()
	};
	let list = sample().with_example_list(&[
		artifact("far-id", Some("/w/target/debug/examples/show")),
		artifact("far-id", None),
		artifact("other-id", Some("/w/target/debug/examples/other")),
	]);
	let far = Package {
		id: "far-id".to_owned(),
		..Package::default()
	};
	let path_list = |id: &str| -> Vec<PathBuf> {
		list.used_program_list(&sample_binary(id), &[&far])
			.into_iter()
			.map(|program| program.path.clone())
			.collect()
	};
	assert_eq!(
		path_list("two::run"),
		["examples/show", "two"].map(|name| Path::new("/w/target/debug").join(name))
	);
	assert_eq!(path_list("two::bin/two"), Vec::<PathBuf>::new());
}

#[test]
fn order_of_the_messages_changes_nothing() {
	let program_list = |reversed: bool| {
		let mut artifact_list = ["b", "a"].map(|name| Artifact {
			example: Some(PathBuf::from(name)),
			package: "far-id".to_owned(),
			..Artifact::default()
		});
		if reversed {
			artifact_list.reverse();
		}
		let far = Package {
			id: "far-id".to_owned(),
			..Package::default()
		};
		let list = sample().with_example_list(&artifact_list);
		let used_list = list.used_program_list(&sample_binary("two::run"), &[&far]);
		used_list.into_iter().cloned().collect::<Vec<Program>>()
	};
	assert_eq!(program_list(false), program_list(true));
}

#[test]
fn static_library_is_no_program() {
	let json = listing(Path::new("/w")).replace(
		r#"{"name":"two","kind":"bin-exe""#,
		r#"{"name":"part","kind":"dylib","path":"debug/libpart.rlib"},{"name":"two","kind":"bin-exe""#,
	);
	let list = BinaryList::from_json(json.as_bytes()).unwrap();
	assert_eq!(list.program_list.len(), 1);
}

#[test]
fn dynamic_library_of_any_package_is_used_by_every_binary() {
	let mut list = sample();
	list.program_list.push(Program {
		is_dynamic_library: true,
		package: "far".to_owned(),
		path: "/w/target/debug/libfar.so".into(),
	});
	assert_eq!(list.used_program_list(&sample_binary("one"), &[]).len(), 1);
	assert_eq!(
		list.used_program_list(&sample_binary("two::run"), &[])
			.len(),
		2
	);
}

#[test]
fn group_is_the_name_nextest_reports() {
	assert_eq!(sample_binary("one").group(), "one::one");
	assert_eq!(sample_binary("two::bin/two").group(), "two::two");
	assert_eq!(sample_binary("two::run").group(), "two::run");
}
