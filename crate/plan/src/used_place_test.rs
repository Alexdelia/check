use std::path::{Path, PathBuf};
use std::slice;
use std::sync::Arc;

use trace::{Access, ProjectRoot, Role};

use crate::recorded_test::bench;
use crate::used_place::UsedPlace;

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
	let used_place =
		UsedPlace::new(&workspace, &[], Arc::default()).at(place, slice::from_ref(&run_folder));
	let root = ProjectRoot::new(place);
	let role =
		|path: &Path, access: Access| used_place.role(path, access, &root, &workspace.listing.tree);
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
	let used_place = UsedPlace::new(&workspace, &[], Arc::default()).at(&bench.disk.root, &[]);
	let root = ProjectRoot::new(&bench.disk.root);
	let role = |name: &str, access: Access| {
		used_place.role(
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

#[test]
fn state_of_a_tool_is_known_by_its_name_or_by_who_wrote_it() {
	let bench = bench();
	bench.disk.write("app/pubspec.yaml", "");
	let workspace = bench.workspace();
	let place = &bench.disk.root;
	let used_place =
		UsedPlace::new(&workspace, &[("HOME".into(), "/h".into())], Arc::default()).at(place, &[]);
	let root = ProjectRoot::new(place);
	let role = |name: &str| {
		used_place.role(
			&place.join(name),
			Access::Read,
			&root,
			&workspace.listing.tree,
		)
	};
	for name in [
		"d/__pycache__/a.pyc",
		".mypy_cache",
		".dart_tool/test/a",
		"app/.dart_tool/pub/bin/a",
		"/h/.dartServer/a",
		"/h/.config/flutter/tool_state",
		"/usr/lib/python/__pycache__/a.pyc",
	] {
		assert_eq!(role(name), Role::Never, "{name}");
	}
	for name in [
		"/h/.cache/pylint/a",
		"/h/.local/state/a",
		".tox/a",
		".dart_tool/build/a",
		"app/build/test_cache/a",
	] {
		assert_eq!(role(name), Role::OwnWriteNever(name.into()), "{name}");
	}
	for name in [
		"/h/.cache/nix/a",
		"/h/.config/a",
		".dart_tool/package_config.json",
		"build/test_cache/a",
		"d/build/a",
	] {
		assert_eq!(role(name), environment(name), "{name}");
	}
}

#[test]
fn program_is_known_by_the_name_path_leads_to() {
	let bench = bench();
	for name in ["../one/tool", "../two/tool", "../two/late"] {
		bench.disk.write(name, "");
		bench.disk.mode(name, 0o755);
	}
	bench.disk.write("../one/text", "");
	let workspace = bench.workspace();
	let top = bench.disk.root.parent().unwrap();
	let list = format!("{top}/one:{top}/two", top = top.display());
	let used_place = UsedPlace::new(&workspace, &[("PATH".into(), list.into())], Arc::default())
		.at(&bench.disk.root, &[]);
	let root = ProjectRoot::new(&bench.disk.root);
	let role = |name: &str, access: Access| {
		used_place.role(&top.join(name), access, &root, &workspace.listing.tree)
	};
	for (name, access) in [
		("one/tool", Access::Read),
		("one/late", Access::Absent),
		("two/late", Access::Read),
		("one/nowhere", Access::Absent),
	] {
		let program = Path::new(name).file_name().unwrap().to_owned();
		assert_eq!(role(name, access), Role::Program(program), "{name}");
	}
	for (name, access) in [
		("two/tool", Access::Read),
		("two/tool", Access::Absent),
		("one/text", Access::Read),
		("elsewhere/tool", Access::Read),
	] {
		let path = top.join(name);
		assert_eq!(role(name, access), Role::Environment(path), "{name}");
	}
}
