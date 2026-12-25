use std::path::Path;

use crate::test_support::metadata;
use crate::workspace::{Package, Workspace};

fn package(name: &str, dependency_list: &[&str]) -> Package {
	Package {
		dependency_list: dependency_list
			.iter()
			.map(|dependency| Path::new("/w").join(dependency))
			.collect(),
		directory: Path::new("/w").join(name),
		has_outside_target: false,
		id: format!("{name}-id"),
		name: name.to_owned(),
	}
}

#[test]
fn only_local_packages_and_member_crate_names_are_kept() {
	let workspace = Workspace::from_metadata(metadata(Path::new("/w")).as_bytes()).unwrap();
	assert_eq!(workspace.root, Path::new("/w"));
	assert_eq!(
		workspace.crate_name_set.iter().collect::<Vec<_>>(),
		[
			"one",
			"one_tests",
			"run",
			"two",
			"two_tool",
			"two_tool_tests"
		]
	);
	assert_eq!(
		workspace
			.package_list
			.iter()
			.map(|found| found.id.as_str())
			.collect::<Vec<_>>(),
		["one-id", "two-id"]
	);
	assert_eq!(
		workspace.package("two-id").unwrap().directory,
		Path::new("/w/crate/two")
	);
	assert_eq!(workspace.package("far-id"), None);
	assert_eq!(Workspace::from_metadata(b"{}"), None);
}

#[test]
fn closure_follows_circles_and_leaves_the_package_out() {
	let workspace = Workspace {
		package_list: vec![
			package("a", &["a", "b", "outside"]),
			package("b", &["c"]),
			package("c", &["a", "b"]),
			package("d", &["a"]),
		],
		..Workspace::default()
	};
	let name_list = |id: &str| {
		workspace
			.dependency_closure(workspace.package(id).unwrap())
			.into_iter()
			.map(|found| found.name.as_str())
			.collect::<Vec<_>>()
	};
	assert_eq!(name_list("a-id"), ["b", "c"]);
	assert_eq!(name_list("d-id"), ["a", "b", "c"]);
}

#[test]
fn target_outside_of_its_package_is_told() {
	let with_target = |place: &str| {
		let name = "\"kind\":[\"bin\"],\"name\":\"two\"";
		let text =
			metadata(Path::new("/w")).replace(name, &format!("\"src_path\":\"{place}\",{name}"));
		let workspace = Workspace::from_metadata(text.as_bytes()).unwrap();
		workspace.package("two-id").unwrap().has_outside_target
	};
	assert!(with_target("/w/shared/main.rs"));
	assert!(!with_target("/w/crate/two/src/main.rs"));
}
