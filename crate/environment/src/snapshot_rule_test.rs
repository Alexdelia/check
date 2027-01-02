use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use crate::test_support::{Sandbox, command};

fn value<'map>(variable_map: &'map BTreeMap<OsString, OsString>, name: &str) -> Option<&'map Path> {
	variable_map.get(OsStr::new(name)).map(Path::new)
}

fn in_snapshot(sandbox: &Sandbox, argv: &[&str]) -> BTreeMap<OsString, OsString> {
	sandbox.variable_map_in(&command(argv), &sandbox.path("snapshot"))
}

#[test]
fn environment_of_the_worktree_is_used_where_it_lies() {
	let sandbox = Sandbox::new();
	let folder = sandbox.python("work/one/.venv");
	let variable_map = in_snapshot(&sandbox, &["pytest"]);
	assert_eq!(value(&variable_map, "VIRTUAL_ENV"), Some(folder.as_path()));
	assert!(
		variable_map[OsStr::new("PATH")]
			.to_str()
			.unwrap()
			.starts_with(folder.join("bin").to_str().unwrap())
	);
}

#[test]
fn uv_never_syncs_an_environment_of_the_user_from_a_snapshot() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	let uv = ["uv", "run", "pytest"];
	let far = sandbox.python("far");
	for (given, seen) in [
		(far.as_path(), None),
		(Path::new("own"), Some(Path::new("own"))),
	] {
		sandbox.set("UV_PROJECT_ENVIRONMENT", given);
		let variable_map = in_snapshot(&sandbox, &uv);
		assert_eq!(value(&variable_map, "VIRTUAL_ENV"), None);
		assert_eq!(value(&variable_map, "UV_PROJECT_ENVIRONMENT"), seen);
		assert_eq!(
			value(
				&sandbox.variable_map(&command(&uv)),
				"UV_PROJECT_ENVIRONMENT"
			),
			Some(given)
		);
	}
}

#[test]
fn launcher_without_environment_makes_none_in_the_home() {
	let mut sandbox = Sandbox::new();
	for (launcher, name) in [
		("poetry", "POETRY_VIRTUALENVS_PATH"),
		("pipenv", "WORKON_HOME"),
	] {
		let argv = [launcher, "run", "pytest"];
		assert_eq!(
			value(&in_snapshot(&sandbox, &argv), name),
			Some(Path::new("/private/tmp"))
		);
		assert_eq!(value(&sandbox.variable_map(&command(&argv)), name), None);
		sandbox.set("VIRTUAL_ENV", sandbox.python("far"));
		assert_eq!(value(&in_snapshot(&sandbox, &argv), name), None);
		sandbox.unset("VIRTUAL_ENV");
	}
}

#[test]
fn command_that_hides_the_launcher_makes_no_environment_in_the_home_either() {
	let sandbox = Sandbox::new();
	let variable_map = in_snapshot(&sandbox, &["make", "test"]);
	for name in ["POETRY_VIRTUALENVS_PATH", "WORKON_HOME"] {
		assert_eq!(value(&variable_map, name), Some(Path::new("/private/tmp")));
	}
	drop(sandbox.python("work/one/.venv"));
	assert_eq!(
		value(&in_snapshot(&sandbox, &["make"]), "WORKON_HOME"),
		None
	);
}

#[test]
fn environment_named_for_uv_is_never_synced_by_a_recipe_from_a_snapshot() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("work/one/uv.lock", ""));
	let far = sandbox.python("far");
	drop(sandbox.python("work/one/own"));
	for (given, seen) in [
		(far.as_path(), None),
		(Path::new("own"), Some(Path::new("own"))),
	] {
		sandbox.set("UV_PROJECT_ENVIRONMENT", given);
		assert_eq!(
			value(&in_snapshot(&sandbox, &["make"]), "UV_PROJECT_ENVIRONMENT"),
			seen
		);
	}
}

#[test]
fn uv_finds_no_program_of_the_environment_of_the_worktree() {
	let sandbox = Sandbox::new();
	let folder = sandbox.python("work/one/.venv").join("bin");
	let holds = |argv: &[&str]| {
		in_snapshot(&sandbox, argv)[OsStr::new("PATH")]
			.to_str()
			.unwrap()
			.contains(folder.to_str().unwrap())
	};
	assert!(!holds(&["uv", "run", "pytest"]));
	assert!(holds(&["bash", "-c", "uv run pytest"]));
}

#[test]
fn uv_does_not_learn_of_the_conda_environment_of_the_user() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("conda/conda-meta/history", ""));
	sandbox.set("CONDA_PREFIX", sandbox.path("conda"));
	sandbox.set("CONDA_DEFAULT_ENV", "dev");
	for argv in [
		["uv", "run", "x"],
		["uv", "pip", "install"],
		["bash", "-c", "uv pip install x"],
	] {
		let variable_map = in_snapshot(&sandbox, &argv);
		for name in ["CONDA_PREFIX", "CONDA_DEFAULT_ENV"] {
			assert_eq!(value(&variable_map, name), None, "{argv:?}");
			assert!(value(&sandbox.variable_map(&command(&argv)), name).is_some());
		}
	}
	assert!(value(&in_snapshot(&sandbox, &["make"]), "CONDA_PREFIX").is_some());
}

#[test]
fn setting_of_a_launcher_names_the_snapshot() {
	let mut sandbox = Sandbox::new();
	let check = command(&["uv", "run", "pytest"]);
	for (name, inside) in [
		("UV_PROJECT", ""),
		("UV_CONFIG_FILE", "dx/uv.toml"),
		("UV_ENV_FILE", ".env"),
	] {
		sandbox.set(name, sandbox.root.join(inside));
		assert_eq!(
			value(&in_snapshot(&sandbox, &["uv", "run", "pytest"]), name),
			Some(sandbox.path("snapshot").join(inside).as_path())
		);
		assert_eq!(
			value(&sandbox.variable_map(&check), name),
			Some(sandbox.root.join(inside).as_path())
		);
	}
}

#[test]
fn folder_of_the_project_is_the_one_of_the_snapshot_when_it_holds_it() {
	let mut sandbox = Sandbox::new();
	fs::create_dir_all(sandbox.path("work/one/ignored")).unwrap();
	fs::create_dir_all(sandbox.path("snapshot")).unwrap();
	sandbox.set("OWN_ROOT", sandbox.root.clone());
	sandbox.set("OWN_CACHE", sandbox.path("work/one/ignored"));
	let variable_map = in_snapshot(&sandbox, &["tool"]);
	assert_eq!(
		value(&variable_map, "OWN_ROOT"),
		Some(sandbox.path("snapshot").as_path())
	);
	assert_eq!(
		value(&variable_map, "OWN_CACHE"),
		Some(sandbox.path("work/one/ignored").as_path())
	);
}

#[test]
fn uv_never_installs_through_the_links_of_a_snapshot() {
	let sandbox = Sandbox::new();
	for argv in [["uv", "run", "pytest"].as_slice(), &["make"]] {
		assert_eq!(value(&in_snapshot(&sandbox, argv), "UV_NO_SYNC"), None);
	}
	drop(sandbox.python("work/one/.venv"));
	for argv in [["uv", "run", "pytest"].as_slice(), &["make"]] {
		assert_eq!(
			value(&in_snapshot(&sandbox, argv), "UV_NO_SYNC"),
			Some(Path::new("1"))
		);
		assert_eq!(
			value(&sandbox.variable_map(&command(argv)), "UV_NO_SYNC"),
			None
		);
	}
}
