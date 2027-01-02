use std::path::{Path, PathBuf};
use std::slice;
use std::sync::Arc;

use trace::{Access, ProjectRoot, Role};

use crate::recorded_test::bench;
use crate::test_support::bench::Bench;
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

fn tool_role(bench: &Bench, name: &str) -> Role {
	let workspace = bench.workspace();
	let place = &bench.disk.root;
	UsedPlace::new(&workspace, &[("HOME".into(), "/h".into())], Arc::default())
		.at(place, &[])
		.role(
			&place.join(name),
			Access::Read,
			&ProjectRoot::new(place),
			&workspace.listing.tree,
		)
}

#[test]
fn state_of_a_tool_is_known_by_its_name_or_by_who_wrote_it() {
	let bench = bench();
	bench.disk.write("app/pubspec.yaml", "");
	let role = |name: &str| tool_role(&bench, name);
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
fn environment_of_a_test_runner_counts_as_the_run_left_it() {
	let mut bench = bench();
	bench.ignore(".tox/py/pyvenv.cfg", "");
	bench.ignore(".nox/t/conda-meta/history", "");
	for name in [
		".tox/py",
		".tox/py/lib/site-packages",
		".tox/py/lib/tmp/a",
		".nox/t/bin/a",
	] {
		assert_eq!(
			tool_role(&bench, name),
			Role::OwnWriteLeft(name.into()),
			"{name}"
		);
	}
	for name in [
		".tox/log/a",
		".tox/py/.tox-info.json",
		".tox/py/log/1-commands[0].log",
		".tox/py/tmp",
	] {
		assert_eq!(
			tool_role(&bench, name),
			Role::OwnWriteNever(name.into()),
			"{name}"
		);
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

#[test]
fn environment_below_the_cache_folder_is_no_state_of_a_tool() {
	let bench = bench();
	let home = bench.disk.path("../home");
	for name in ["poetry/one/pyvenv.cfg", "conda/two/conda-meta/history"] {
		bench.disk.write(&format!("../home/.cache/{name}"), "");
	}
	let workspace = bench.workspace();
	let place = &bench.disk.root;
	let used_place = UsedPlace::new(
		&workspace,
		&[("HOME".into(), home.clone().into())],
		Arc::default(),
	);
	let root = ProjectRoot::new(place);
	let role = |known: &UsedPlace, name: &str| {
		known.role(
			&home.join(".cache").join(name),
			Access::List,
			&root,
			&workspace.listing.tree,
		)
	};
	let path = |name: &str| home.join(".cache").join(name);
	let own_place = used_place.at(place, &[]);
	for name in [
		"poetry/one",
		"poetry/one/lib/site-packages",
		"poetry/one/lib/site-packages/a.py",
		"conda/two/lib",
	] {
		assert_eq!(
			role(&own_place, name),
			Role::Environment(path(name)),
			"{name}"
		);
	}
	for name in ["poetry", "poetry/three/lib", "conda"] {
		assert_eq!(
			role(&own_place, name),
			Role::OwnWriteNever(path(name)),
			"{name}"
		);
	}
	bench
		.disk
		.write("../home/.cache/poetry/three/pyvenv.cfg", "");
	assert_eq!(
		role(&used_place.at(place, &[]), "poetry/three/lib"),
		Role::Environment(path("poetry/three/lib"))
	);
}

#[test]
fn type_cache_of_mypy_is_known_wherever_it_lies() {
	let mut bench = bench();
	let mark = "# This file is a cache directory tag automatically created by mypy.\n";
	bench.ignore(".cache/own/CACHEDIR.TAG", mark);
	bench.disk.write("../own/CACHEDIR.TAG", mark);
	for name in ["own", "other"] {
		bench.ignore(&format!(".cache/{name}/3.13/cache.db"), "");
	}
	bench.ignore(".cache/other/CACHEDIR.TAG", "Signature: 1\n");
	let workspace = bench.workspace();
	let place = &bench.disk.root;
	let used_place = UsedPlace::new(&workspace, &[], Arc::default()).at(place, &[]);
	let root = ProjectRoot::new(place);
	let role = |name: &str| {
		used_place.role(
			&bench.disk.path(name),
			Access::Read,
			&root,
			&workspace.listing.tree,
		)
	};
	for name in [
		".cache/own/3.13",
		".cache/own/3.13/cache.0.db-shm",
		".cache/own/CACHEDIR.TAG",
	] {
		assert_eq!(role(name), Role::Never, "{name}");
	}
	for name in [
		".cache/own",
		".cache/own/a.whl",
		".cache/other/3.13/cache.db",
	] {
		assert_eq!(role(name), environment(name), "{name}");
	}
}
