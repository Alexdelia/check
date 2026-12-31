use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Caller, terminal_variable_map};

fn name_list(variable_map: &BTreeMap<OsString, OsString>) -> Vec<&str> {
	variable_map
		.keys()
		.map(|name| name.to_str().unwrap())
		.collect()
}

#[test]
fn only_folders_are_kept_for_a_run_without_a_terminal() {
	let mut sandbox = Sandbox::new();
	let conda = sandbox.path("conda");
	drop(sandbox.write("conda/conda-meta/history", ""));
	for (name, value) in [
		("API_TOKEN", "hunter2".into()),
		("CARGO_HOME", sandbox.path("bin")),
		("CONDA_PREFIX", conda.clone()),
		("CONDA_PROMPT_MODIFIER", "(x)".into()),
		("GDAL_DATA", conda.join("share/gdal")),
		("OLDPWD", conda.clone()),
		("PIP_INDEX_URL", "https://me:hunter2@host/simple".into()),
		("UV_INDEX_A_PASSWORD", "hunter2".into()),
		("UV_PROJECT_ENVIRONMENT", ".venv-linux".into()),
		("XDG_CONFIG_HOME", sandbox.path("home")),
		("XDG_DATA_HOME", "/nowhere/at/all".into()),
		("XDG_RUNTIME_DIR", sandbox.path("work")),
	] {
		sandbox.set(name, value);
	}
	assert_eq!(
		name_list(&terminal_variable_map(&sandbox.caller)),
		[
			"CARGO_HOME",
			"CONDA_PREFIX",
			"GDAL_DATA",
			"UV_PROJECT_ENVIRONMENT",
			"XDG_CONFIG_HOME",
			"XDG_RUNTIME_DIR",
		]
	);
}

#[test]
fn caller_takes_only_what_it_lacks() {
	let caller = Caller {
		variable_map: BTreeMap::from([
			("CARGO_HOME".into(), "/own".into()),
			("PUB_CACHE".into(), "".into()),
		]),
		..Caller::default()
	};
	let terminal_map = BTreeMap::from([
		("CARGO_HOME".into(), "/other".into()),
		("JAVA_HOME".into(), "/java".into()),
		("PUB_CACHE".into(), "/pub".into()),
	]);
	let completed = caller.completed(vec![PathBuf::from("/a")], &terminal_map);
	assert_eq!(completed.terminal_folder_list, [PathBuf::from("/a")]);
	for (name, value) in [
		("CARGO_HOME", "/own"),
		("JAVA_HOME", "/java"),
		("PUB_CACHE", "/pub"),
	] {
		assert_eq!(completed.variable(name), Some(OsStr::new(value)));
	}
}

#[test]
fn active_environment_is_never_mixed_with_the_one_of_the_terminal() {
	let sandbox = Sandbox::new();
	let terminal_map = BTreeMap::from([
		("VIRTUAL_ENV".into(), sandbox.python("one").into()),
		("PUB_CACHE".into(), "/pub".into()),
	]);
	let caller = Caller {
		variable_map: BTreeMap::from([("CONDA_PREFIX".into(), "/conda".into())]),
		..Caller::default()
	};
	let completed = caller.completed(Vec::new(), &terminal_map);
	assert_eq!(completed.variable("VIRTUAL_ENV"), None);
	assert_eq!(completed.variable("PUB_CACHE"), Some(OsStr::new("/pub")));
}
