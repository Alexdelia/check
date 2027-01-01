use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use crate::test_support::{Sandbox, command, preset_command};

fn value(variable_map: &BTreeMap<OsString, OsString>, name: &str) -> Option<OsString> {
	variable_map.get(OsStr::new(name)).cloned()
}

#[test]
fn folder_of_a_tool_is_given_to_every_check_and_keyed() {
	let mut sandbox = Sandbox::new();
	for name in [
		"PUB_CACHE",
		"UV_CACHE_DIR",
		"MISE_DATA_DIR",
		"JAVA_HOME",
		"UV_PYTHON_INSTALL_DIR",
		"PYENV_ROOT",
	] {
		for check in [command(&["tool"]), preset_command(&["tool"])] {
			let part = format!("environment {name}");
			let before = sandbox.environment(&check).part_map;
			sandbox.set(name, sandbox.path("bin"));
			assert_eq!(
				value(&sandbox.variable_map(&check), name),
				Some(sandbox.path("bin").into())
			);
			assert_ne!(
				sandbox.environment(&check).part_map.get(&part),
				before.get(&part)
			);
			sandbox.unset(name);
		}
	}
}

#[test]
fn value_that_names_no_folder_is_not() {
	let mut sandbox = Sandbox::new();
	sandbox.set("PUB_CACHE", "/nowhere/at/all");
	sandbox.set("SECRET_ROOT", "hunter2");
	sandbox.set("CHECK_ROOT", sandbox.path("bin"));
	sandbox.set("TOOL_FOLDER", sandbox.path("bin"));
	let variable_map = sandbox.variable_map(&command(&["tool"]));
	for name in ["PUB_CACHE", "SECRET_ROOT", "CHECK_ROOT", "TOOL_FOLDER"] {
		assert_eq!(value(&variable_map, name), None, "{name}");
	}
}

#[test]
fn dev_shell_wins_over_the_folder_of_the_caller() {
	let mut sandbox = Sandbox::new();
	sandbox.set("CARGO_HOME", sandbox.path("bin"));
	let own = sandbox.path("home");
	sandbox.shell_with(&[], &[("CARGO_HOME", own.as_os_str())]);
	let check = command(&["tool"]);
	assert_eq!(
		value(&sandbox.variable_map(&check), "CARGO_HOME"),
		Some(own.into())
	);
	let part = sandbox.part(&check, "environment CARGO_HOME");
	sandbox.unset("CARGO_HOME");
	assert_eq!(sandbox.part(&check, "environment CARGO_HOME"), part);
}
