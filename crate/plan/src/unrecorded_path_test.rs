use std::path::{Path, PathBuf};
use std::slice;
use std::sync::Arc;

use trace::{Access, ProjectRoot, Role};

use crate::recorded_test::bench;
use crate::unrecorded_path::UnrecordedPath;

fn environment(name: &str) -> Role {
	Role::Environment(PathBuf::from(name))
}

#[test]
fn every_path_has_the_role_of_its_place() {
	let mut bench = bench();
	bench.disk.write("d/known", "1");
	bench.disk.write("temporary/x", "1");
	bench.ignore(".venv/a", "1");
	let workspace = bench.workspace();
	let place = &bench.disk.root;
	let run_folder = place.parent().unwrap().join("run");
	let unrecorded = UnrecordedPath::new(&workspace, &[], Arc::default())
		.at(place, slice::from_ref(&run_folder));
	let root = ProjectRoot::new(place);
	let role =
		|path: &Path, access: Access| unrecorded.role(path, access, &root, &workspace.listing.tree);
	let tree = |name: &str| Role::Tree {
		id: None,
		path: PathBuf::from(name),
	};
	let below = |name: &str| place.join(name);

	assert!(
		matches!(role(&below("a.txt"), Access::Stat), Role::Tree { id: Some(_), path } if path == Path::new("a.txt"))
	);
	assert_eq!(role(place, Access::List), tree(""));
	assert_eq!(role(&below("d"), Access::List), tree("d"));
	assert_eq!(role(&below("d/none"), Access::Absent), tree("d/none"));
	assert_eq!(role(&below("none"), Access::Absent), tree("none"));
	for (name, access) in [
		(".venv/a", Access::Read),
		(".venv", Access::List),
		(".venv/none", Access::Absent),
	] {
		assert_eq!(role(&below(name), access), environment(name), "{name}");
	}
	assert_eq!(
		role(Path::new("/etc/a"), Access::Read),
		environment("/etc/a")
	);
	for path in [
		below("target/check/x"),
		run_folder.join("x"),
		run_folder.join("x/.git"),
		workspace.repository.temporary().join("x"),
	] {
		assert_eq!(role(&path, Access::Read), Role::Never, "{path:?}");
	}
}

#[test]
fn state_of_the_repository_is_told_from_its_place_and_from_the_own_folder() {
	let bench = bench();
	let mut workspace = bench.workspace();
	workspace.repository.path = bench.disk.path(".git/check");
	let unrecorded = UnrecordedPath::new(&workspace, &[], Arc::default()).at(&bench.disk.root, &[]);
	let root = ProjectRoot::new(&bench.disk.root);
	let role = |name: &str, access: Access| {
		unrecorded.role(
			&bench.disk.path(name),
			access,
			&root,
			&workspace.listing.tree,
		)
	};
	for (name, access) in [
		(".git", Access::Stat),
		(".git/commondir", Access::Absent),
		(".git/info/exclude", Access::Read),
	] {
		assert_eq!(role(name, access), environment(name), "{name}");
	}
	for (name, access) in [
		(".git", Access::List),
		(".git/HEAD", Access::Read),
		(".git/MERGE_HEAD", Access::Absent),
		(".git/info", Access::List),
		(".git/refs", Access::Stat),
	] {
		assert_eq!(role(name, access), Role::Repository, "{name}");
	}
	for access in [Access::Absent, Access::List, Access::Read] {
		let own = role(".git/check/temporary/x", access);
		assert_eq!(own, Role::Never, "{access:?}");
	}
}
