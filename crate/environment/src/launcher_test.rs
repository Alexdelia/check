use std::ffi::OsStr;
use std::fs;

use crate::test_support::{Sandbox, command, preset_command};

fn given(argv: &[&str], name: &str) -> bool {
	let mut sandbox = Sandbox::new();
	sandbox.set(name, "x");
	let is_given = sandbox
		.variable_map(&command(argv))
		.contains_key(OsStr::new(name));
	let is_keyed = sandbox
		.environment(&command(argv))
		.part_map
		.contains_key(&format!("environment {name}"));
	assert_eq!(is_given, is_keyed);
	is_given
}

#[test]
fn launcher_gets_its_own_variables() {
	for argv in [
		["uv", "run", "x"].as_slice(),
		&["uvx", "x"],
		&["/usr/bin/uv", "run"],
		&["bash", "-c", "cd x && uv run pytest"],
		&["python", "-m", "uv", "run"],
	] {
		assert!(given(argv, "UV_X"), "{argv:?}");
	}
	assert!(given(&["poetry", "run", "x"], "POETRY_HTTP_TIMEOUT"));
	assert!(given(&["tox"], "TOX_PARALLEL_NO_SPINNER"));
}

#[test]
fn other_programs_do_not() {
	for argv in [
		["pytest"].as_slice(),
		&["cat", "uv.lock"],
		&["poetry", "run"],
	] {
		assert!(!given(argv, "UV_X"), "{argv:?}");
	}
}

#[test]
fn mark_of_a_running_launcher_stays_out() {
	assert!(!given(&["uv", "run"], "UV_RUN_RECURSION_DEPTH"));
	assert!(!given(&["poetry", "run"], "POETRY_ACTIVE"));
}

#[test]
fn launcher_whose_environment_is_not_known_is_not_stored() {
	let mut sandbox = Sandbox::new();
	let check = command(&["poetry", "run", "pytest"]);
	let told = sandbox.environment(&check).uncompared.unwrap();
	assert!(told.starts_with("poetry keeps its environment elsewhere"));
	assert_eq!(
		sandbox.environment(&command(&["uv", "run"])).uncompared,
		None
	);
	sandbox.set("VIRTUAL_ENV", sandbox.python("far/away"));
	assert_eq!(sandbox.environment(&check).uncompared, None);
}

#[test]
fn launcher_behind_a_recipe_is_not_stored_beside_its_lock_file() {
	let sandbox = Sandbox::new();
	let mut own = command(&["make", "test"]);
	own.directory = "app/deep".into();
	fs::create_dir_all(sandbox.root.join("app/deep")).unwrap();
	drop(sandbox.write("work/one/app/pyproject.toml", "[tool.poetry]\n"));
	assert_eq!(sandbox.environment(&own).uncompared, None);
	drop(sandbox.program("bin/poetry", "x"));
	let told = sandbox.environment(&own).uncompared.unwrap();
	assert!(told.starts_with("poetry keeps its environment elsewhere"));
	assert_eq!(
		sandbox.environment(&preset_command(&["typos"])).uncompared,
		None
	);
	drop(sandbox.python("work/one/.venv"));
	assert_eq!(sandbox.environment(&own).uncompared, None);
}

#[test]
fn launcher_with_environments_of_its_own_is_never_stored() {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	for name in ["hatch", "nox", "tox"] {
		let told = sandbox.environment(&command(&[name])).uncompared.unwrap();
		assert!(told.starts_with(name), "{told}");
	}
}

#[test]
fn conda_base_is_not_the_environment_of_poetry() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("conda/conda-meta/history", ""));
	sandbox.set("CONDA_PREFIX", sandbox.path("conda"));
	sandbox.set("CONDA_DEFAULT_ENV", "base");
	let check = command(&["poetry", "run", "pytest"]);
	assert_eq!(sandbox.environment(&check).uncompared, None);
	fs::create_dir_all(sandbox.path("conda/condabin")).unwrap();
	assert!(sandbox.environment(&check).uncompared.is_some());
	assert_eq!(
		sandbox.variable_map(&check)[OsStr::new("CONDA_DEFAULT_ENV")],
		"base"
	);
	let in_snapshot = sandbox.variable_map_in(&check, &sandbox.path("snapshot"));
	assert!(in_snapshot.contains_key(OsStr::new("POETRY_VIRTUALENVS_PATH")));
}
