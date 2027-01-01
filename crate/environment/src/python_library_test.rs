use std::collections::BTreeSet;
use std::fs;

use jiff::SignedDuration;

use crate::test_support::{Sandbox, command, preset_command};

const SITE: &str = "python3.13/site-packages/six-1.dist-info/RECORD";

fn package_set(sandbox: &Sandbox, name: &str) -> BTreeSet<String> {
	sandbox
		.environment(&command(&[name]))
		.part_map
		.keys()
		.filter_map(|part| part.strip_prefix("packages "))
		.map(|folder| folder.replace(sandbox.folder.path().to_str().unwrap(), ""))
		.collect()
}

fn changes_the_part(sandbox: &mut Sandbox, library: &str) {
	let name = format!(
		"packages {folder}",
		folder = sandbox.path(library).display()
	);
	let own = command(&["make"]);
	let before = sandbox.part(&own, &name);
	drop(sandbox.write(&format!("{library}/{SITE}"), "other"));
	sandbox.now = sandbox
		.now
		.checked_add(SignedDuration::from_secs(1))
		.unwrap();
	assert_ne!(sandbox.part(&own, &name), before);
}

#[test]
fn packages_in_the_home_of_the_user_count() {
	let mut sandbox = Sandbox::new();
	assert_eq!(package_set(&sandbox, "make"), BTreeSet::new());
	drop(sandbox.write(&format!("home/.local/lib/{SITE}"), "one"));
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from(["/home/.local/lib".to_owned()])
	);
	changes_the_part(&mut sandbox, "home/.local/lib");
	let preset = sandbox.environment(&preset_command(&["typos"]));
	assert!(
		!preset
			.part_map
			.keys()
			.any(|name| name.starts_with("packages "))
	);
	drop(sandbox.python("work/one/.venv"));
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from([".venv".to_owned()])
	);
}

#[test]
fn packages_of_the_python_on_the_path_count() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("usr/bin/python3.13", "x"));
	drop(sandbox.link("bin/python3", sandbox.path("usr/bin/python3.13")));
	drop(sandbox.write(&format!("usr/lib/{SITE}"), "one"));
	drop(sandbox.write(&format!("usr/local/lib/{SITE}"), "one"));
	drop(sandbox.link("usr/lib64", sandbox.path("usr/lib")));
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from(["/usr/lib".to_owned(), "/usr/local/lib".to_owned()])
	);
	changes_the_part(&mut sandbox, "usr/local/lib");
}

#[test]
fn packages_behind_a_shim_count_for_each_version() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("pyenv/shims/python3", "x"));
	drop(sandbox.write(&format!("pyenv/versions/3.13/lib/{SITE}"), "one"));
	sandbox.search_in(&["pyenv/shims"]);
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from(["/pyenv/versions/3.13/lib".to_owned()])
	);
}

#[test]
fn environment_that_shares_the_packages_of_the_system_counts_them() {
	let mut sandbox = Sandbox::new();
	let folder = sandbox.python("work/one/.venv");
	fs::remove_file(folder.join("bin/python")).unwrap();
	drop(sandbox.program("usr/bin/python3.13", "x"));
	drop(sandbox.link(
		"work/one/.venv/bin/python",
		sandbox.path("usr/bin/python3.13"),
	));
	drop(sandbox.write(&format!("usr/lib/{SITE}"), "one"));
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from([".venv".to_owned()])
	);
	drop(sandbox.write(
		"work/one/.venv/pyvenv.cfg",
		"home = /usr/bin\ninclude-system-site-packages = true\n",
	));
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from([".venv".to_owned(), "/usr/lib".to_owned()])
	);
	changes_the_part(&mut sandbox, "usr/lib");
}

#[test]
fn packages_behind_a_shim_of_asdf_or_mise_count() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("usr/bin/mise", "x"));
	drop(sandbox.link("tool/shims/python3", sandbox.path("usr/bin/mise")));
	drop(sandbox.write(&format!("tool/installs/python/3.13/lib/{SITE}"), "one"));
	drop(sandbox.link(
		"tool/installs/python/latest",
		sandbox.path("tool/installs/python/3.13"),
	));
	sandbox.search_in(&["tool/shims"]);
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from(["/tool/installs/python/3.13/lib".to_owned()])
	);
	changes_the_part(&mut sandbox, "tool/installs/python/3.13/lib");
	assert_eq!(sandbox.environment(&command(&["make"])).uncompared, None);
}

#[test]
fn python_behind_the_shims_counts_too() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("tool/shims/python3", "x"));
	drop(sandbox.program("usr/bin/python3", "x"));
	drop(sandbox.write(&format!("usr/lib/{SITE}"), "one"));
	sandbox.search_in(&["tool/shims", "usr/bin"]);
	assert_eq!(
		package_set(&sandbox, "make"),
		BTreeSet::from(["/usr/lib".to_owned()])
	);
	let told = sandbox.environment(&command(&["make"])).uncompared.unwrap();
	assert!(told.contains("tool/shims/python3 hides"), "{told}");
	assert_eq!(
		sandbox.environment(&preset_command(&["typos"])).uncompared,
		None
	);
	fs::create_dir_all(sandbox.path("tool/versions")).unwrap();
	assert_eq!(sandbox.environment(&command(&["make"])).uncompared, None);
}

#[test]
fn folder_the_user_named_for_packages_counts() {
	let sandbox = Sandbox::new();
	let mut own = command(&["make"]);
	drop(own.env_map.insert(
		"PYTHONUSERBASE".to_owned(),
		sandbox.path("far").to_str().unwrap().to_owned(),
	));
	drop(sandbox.write(&format!("far/lib/{SITE}"), "one"));
	let name = format!(
		"packages {folder}",
		folder = sandbox.path("far/lib").display()
	);
	assert!(sandbox.environment(&own).part_map.contains_key(&name));
}
