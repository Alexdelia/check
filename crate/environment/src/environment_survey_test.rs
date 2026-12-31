use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use setting::{Check, Kind};

use crate::test_support::{Sandbox, command, preset_command};
use crate::{EnvironmentKind, EnvironmentSearch, EnvironmentSurvey};

fn found(sandbox: &Sandbox, directory: &str) -> EnvironmentSurvey {
	surveyed(sandbox, directory, &|_| false)
}

fn root_list(survey: &EnvironmentSurvey, sandbox: &Sandbox) -> Vec<String> {
	survey
		.found_list
		.iter()
		.map(|known| {
			let inside = known.root.strip_prefix(sandbox.folder.path()).unwrap();
			inside.to_str().unwrap().to_owned()
		})
		.collect()
}

fn surveyed(
	sandbox: &Sandbox,
	directory: &str,
	is_tracked: &(dyn Fn(&Path) -> bool + Sync),
) -> EnvironmentSurvey {
	EnvironmentSearch {
		caller: &sandbox.caller,
		directory: &sandbox.root.join(directory),
		has_shell: sandbox.shell.is_some(),
		is_tracked,
		joins_the_active: false,
		root: &sandbox.root,
	}
	.survey()
}

#[test]
fn environment_that_is_not_active_is_found() {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	drop(sandbox.program("work/one/.venv/bin/pytest", "x"));
	let environment = sandbox.environment(&preset_command(&["pytest"]));
	assert_eq!(environment.missing_list, Vec::<String>::new());
	assert_eq!(environment.link_list, Vec::<PathBuf>::new());
}

#[test]
fn nearest_environment_of_the_project_goes_before_the_active_one() {
	let mut sandbox = Sandbox::new();
	sandbox.set("VIRTUAL_ENV", sandbox.python("far"));
	assert_eq!(root_list(&found(&sandbox, "a/b"), &sandbox), ["far"]);
	drop(sandbox.python("work/.venv"));
	assert_eq!(root_list(&found(&sandbox, "a/b"), &sandbox), ["far"]);
	drop(sandbox.python("work/one/venv"));
	assert_eq!(
		root_list(&found(&sandbox, "a/b"), &sandbox),
		["work/one/venv"]
	);
	drop(sandbox.python("work/one/.venv"));
	assert_eq!(
		root_list(&found(&sandbox, "a/b"), &sandbox),
		["work/one/.venv"]
	);
	drop(sandbox.python("work/one/a/env"));
	assert_eq!(
		root_list(&found(&sandbox, "a/b"), &sandbox),
		["work/one/a/env"]
	);
}

#[test]
fn environment_named_for_uv_counts_beside_its_lock_file() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	drop(sandbox.python("work/one/own"));
	sandbox.set("UV_PROJECT_ENVIRONMENT", "own");
	assert_eq!(
		root_list(&found(&sandbox, ""), &sandbox),
		["work/one/.venv"]
	);
	drop(sandbox.write("work/one/uv.lock", ""));
	assert_eq!(root_list(&found(&sandbox, ""), &sandbox), ["work/one/own"]);
	assert_eq!(
		sandbox.variable_map(&command(&["make"]))[OsStr::new("UV_PROJECT_ENVIRONMENT")],
		"own"
	);
	sandbox.set("UV_PROJECT_ENVIRONMENT", "absent");
	assert_eq!(
		root_list(&found(&sandbox, ""), &sandbox),
		["work/one/.venv"]
	);
}

#[test]
fn several_environments_need_a_choice() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/venv"));
	let other = sandbox.python("work/one/venv311");
	let survey = found(&sandbox, "");
	assert_eq!(survey.found_list.len(), 0);
	assert_eq!(
		survey.rival_text(&sandbox.root).unwrap(),
		"2 environments: venv, venv311"
	);
	let warning_list = |check: &Check| sandbox.environment(check).warning_list;
	assert_eq!(
		warning_list(&command(&["pytest"])),
		["2 environments: venv, venv311, none is used: activate one, or name it .venv"]
	);
	assert_eq!(
		warning_list(&preset_command(&["typos"])),
		Vec::<String>::new()
	);
	drop(sandbox.link("link", &other));
	sandbox.set("VIRTUAL_ENV", sandbox.path("link"));
	let chosen = found(&sandbox, "");
	assert_eq!(root_list(&chosen, &sandbox), ["work/one/venv311"]);
	assert_eq!(chosen.rival_list, Vec::<PathBuf>::new());
}

#[test]
fn folder_git_tracks_is_no_environment() {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/sample"));
	let survey = surveyed(&sandbox, "", &|path| path == Path::new("sample/pyvenv.cfg"));
	assert_eq!(survey, EnvironmentSurvey::default());
}

#[test]
fn conda_environment_brings_the_variables_that_name_it() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("conda/conda-meta/history", ""));
	let conda = sandbox.path("conda");
	sandbox.set("CONDA_PREFIX", &conda);
	sandbox.set("PROJ_DATA", conda.join("share/proj"));
	sandbox.set("CONDA_SECRET", "hunter2");
	sandbox.set("CONDA_DEFAULT_ENV", "own");
	let survey = found(&sandbox, "");
	assert_eq!(survey.found_list[0].kind, EnvironmentKind::Conda);
	assert_eq!(survey.found_list[0].variable_map.len(), 3);
	let part_map = sandbox.environment(&command(&["python"])).part_map;
	drop(sandbox.write("conda/conda-meta/proj-9.0-0.json", ""));
	sandbox.now += jiff::SignedDuration::from_secs(1);
	let name = format!("packages {conda}", conda = conda.display());
	assert_ne!(sandbox.part(&command(&["python"]), &name), part_map[&name]);
	fs::create_dir_all(sandbox.path("conda/condabin")).unwrap();
	assert_eq!(found(&sandbox, "").found_list.len(), 1);
	sandbox.shell_with(&[], &[]);
	assert_eq!(found(&sandbox, "").found_list.len(), 0);
}

#[test]
fn flutter_of_the_project_is_found_beside_python() {
	let sandbox = Sandbox::new();
	drop(sandbox.program("sdk/bin/flutter", "x"));
	drop(sandbox.link("work/one/.fvm/flutter_sdk", sandbox.path("sdk")));
	drop(sandbox.python("work/one/.venv"));
	assert_eq!(
		root_list(&found(&sandbox, "app"), &sandbox),
		["work/one/.fvm/flutter_sdk", "work/one/.venv"]
	);
}

#[test]
fn other_packages_give_another_part() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	let site = "work/one/.venv/lib/python3.13/site-packages";
	let mut seen_list = Vec::new();
	for (file, text) in [
		("lib-1.0.dist-info/RECORD", "a"),
		("lib-1.0.dist-info/RECORD", "b"),
		("lib-1.0.dist-info/direct_url.json", "{}"),
		("own.pth", "/a"),
		("own.pth", "/b"),
		("new.py", ""),
		("../../../pyvenv.cfg", "version = 3.14"),
	] {
		drop(sandbox.write(&format!("{site}/{file}"), text));
		sandbox.now += jiff::SignedDuration::from_secs(1);
		let part = sandbox.part(&command(&["make"]), "packages .venv");
		assert!(!seen_list.contains(&part), "{file} {text}");
		seen_list.push(part);
	}
	assert_eq!(
		sandbox
			.environment(&preset_command(&["typos"]))
			.part_map
			.get("packages .venv"),
		None
	);
}

#[test]
fn environment_of_another_purpose_is_not_the_one_of_poetry() {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/venv-docs"));
	let guessed = |argv: &[&str]| sandbox.environment(&command(argv)).guessed;
	assert_eq!(guessed(&["pytest"]).as_deref(), Some("venv-docs"));
	assert_eq!(guessed(&["poetry", "run", "pytest"]), None);
	drop(sandbox.write("work/one/poetry.lock", ""));
	assert_eq!(guessed(&["pytest"]), None);
	assert_eq!(found(&sandbox, "").found_list.len(), 0);
}

#[test]
fn active_environment_that_is_left_out_is_told() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	sandbox.set("VIRTUAL_ENV", sandbox.python("work/one/venv311"));
	assert_eq!(
		sandbox.environment(&command(&["pytest"])).warning_list,
		["venv311 is active, .venv is used"]
	);
	for other in ["work/one/.venv", "far"] {
		sandbox.set("VIRTUAL_ENV", sandbox.python(other));
		assert_eq!(found(&sandbox, "").left_out, None);
	}
}

#[test]
fn upgrade_of_flutter_in_the_same_folder_gives_another_part() {
	let sandbox = Sandbox::new();
	drop(sandbox.program("sdk/bin/flutter", "x"));
	drop(sandbox.link("work/one/.fvm/flutter_sdk", sandbox.path("sdk")));
	let part = || sandbox.part(&command(&["make"]), "packages .fvm/flutter_sdk");
	let mut seen_list = vec![part()];
	for mark in [
		"bin/cache/flutter.version.json",
		"bin/cache/dart-sdk/version",
		"bin/internal/engine.version",
		"version",
	] {
		drop(sandbox.write(&format!("sdk/{mark}"), "1"));
		let now = part();
		assert!(!seen_list.contains(&now), "{mark}");
		seen_list.push(now);
	}
}

#[test]
fn preset_that_imports_from_the_environment_is_stored() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	let mut check = preset_command(&["ty"]);
	if let Kind::Command(tool) = &mut check.kind {
		tool.package_env = vec!["PYTHONPATH".to_owned(), "VIRTUAL_ENV".to_owned()];
	}
	assert_eq!(sandbox.environment(&check).uncompared, None);
	drop(
		check
			.env_map
			.insert("VIRTUAL_ENV".to_owned(), "/other".to_owned()),
	);
	assert!(sandbox.environment(&check).uncompared.is_some());
	drop(check.env_map.remove("VIRTUAL_ENV"));
	let site = "work/one/.venv/lib/python3.13/site-packages/a-1.dist-info/RECORD";
	let before = sandbox.part(&check, "packages .venv");
	drop(sandbox.write(site, "a"));
	sandbox.now += jiff::SignedDuration::from_secs(1);
	assert_ne!(sandbox.part(&check, "packages .venv"), before);
}
