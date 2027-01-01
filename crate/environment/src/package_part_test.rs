use setting::Check;

use crate::CheckEnvironment;
use crate::test_support::{Sandbox, command, preset_command};

const PACKAGE: &str = "lib/python3.13/site-packages/six-1.dist-info/RECORD";

fn moved(sandbox: &Sandbox, environment: &CheckEnvironment) -> Option<String> {
	environment.moved_package(sandbox.now, &sandbox.store())
}

fn after_a_write(sandbox: &Sandbox, check: &Check, file: &str) -> Option<String> {
	let environment = sandbox.environment(check);
	assert_eq!(moved(sandbox, &environment), None, "{file}");
	drop(sandbox.write(file, "two"));
	moved(sandbox, &environment)
}

#[test]
fn package_that_changes_after_the_plan_is_seen() {
	let sandbox = Sandbox::new();
	let own = command(&["make"]);
	drop(sandbox.python("work/one/.venv"));
	let file = format!("work/one/.venv/{PACKAGE}");
	drop(sandbox.write(&file, "one"));
	let seen = after_a_write(&sandbox, &own, &file);
	assert_eq!(seen.as_deref(), Some(".venv"));
	let typed = preset_command(&["typos"]);
	drop(sandbox.write(&file, "one"));
	assert_eq!(after_a_write(&sandbox, &typed, &file), None);
}

#[test]
fn first_package_of_the_user_is_seen() {
	let sandbox = Sandbox::new();
	let own = command(&["make"]);
	let seen = after_a_write(&sandbox, &own, &format!("home/.local/{PACKAGE}"));
	assert!(seen.unwrap().ends_with("home/.local/lib"));
}

#[test]
fn environment_beside_the_used_one_counts() {
	let sandbox = Sandbox::new();
	let own = command(&["make"]);
	for name in ["venv", "venv311"] {
		drop(sandbox.python(&format!("work/one/{name}")));
	}
	let part_map = sandbox.environment(&own).part_map;
	assert!(part_map.contains_key("packages venv") && part_map.contains_key("packages venv311"));
	drop(sandbox.python("work/one/.venv"));
	let seen = after_a_write(&sandbox, &own, &format!("work/one/venv311/{PACKAGE}"));
	assert_eq!(seen.as_deref(), Some("venv311"));
	let mut typed = preset_command(&["ty"]);
	if let setting::Kind::Command(tool) = &mut typed.kind {
		tool.package_env = vec!["VIRTUAL_ENV".to_owned()];
	}
	let typed_map = sandbox.environment(&typed).part_map;
	assert!(typed_map.contains_key("packages .venv") && !typed_map.contains_key("packages venv"));
}

#[test]
fn flutter_on_the_path_counts_by_its_version() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("sdk/bin/flutter", "x"));
	drop(sandbox.program("sdk/bin/dart", "x"));
	drop(sandbox.link("own/dart", sandbox.path("sdk/bin/dart")));
	let mark = "sdk/bin/cache/flutter.version.json";
	drop(sandbox.write(mark, "3.38.0"));
	for folder in ["sdk/bin", "own"] {
		sandbox.search_in(&[folder]);
		for check in [
			command(&["make"]),
			command(&["flutter", "test"]),
			preset_command(&["dart", "analyze"]),
		] {
			drop(sandbox.write(mark, "3.38.0"));
			let seen = after_a_write(&sandbox, &check, mark).unwrap();
			assert!(seen.ends_with("/sdk"), "{seen}");
		}
		let other = sandbox.environment(&preset_command(&["typos"])).part_map;
		assert!(!other.keys().any(|name| name.starts_with("packages ")));
	}
}
