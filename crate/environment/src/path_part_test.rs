use std::fs;

use setting::{Kind, TestRule};

use jiff::SignedDuration;

use crate::test_support::{Sandbox, command, of_kind, preset_command};

fn part(sandbox: &Sandbox) -> String {
	sandbox.part(&command(&["tool"]), "path")
}

#[test]
fn only_tests_and_own_commands_key_the_search_path() {
	let sandbox = Sandbox::new();
	let holds = |check| sandbox.environment(&check).part_map.contains_key("path");
	assert!(holds(command(&["tool"])));
	assert!(!holds(preset_command(&["tool"])));
	let mut test = of_kind(Kind::Test(TestRule::default()));
	test.preset = Some("test".to_owned());
	assert!(holds(test));
}

#[test]
fn entries_that_hold_nothing_or_repeat_do_not_count() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("file", ""));
	fs::create_dir_all(sandbox.path("two")).unwrap();
	drop(sandbox.link("again", "bin"));
	sandbox.search_in(&["bin", "two"]);
	let plain = part(&sandbox);
	sandbox.search_in(&["absent", "bin", "file", "again", "two", "bin"]);
	assert_eq!(part(&sandbox), plain);
	sandbox.search_in(&["two", "bin"]);
	assert_ne!(part(&sandbox), plain);
	fs::create_dir_all(sandbox.path("absent")).unwrap();
	sandbox.search_in(&["absent", "bin", "two"]);
	assert_ne!(part(&sandbox), plain);
}

#[test]
fn link_to_the_store_is_the_folder_it_reaches() {
	let mut sandbox = Sandbox::new();
	for name in ["aaa-x", "bbb-x"] {
		fs::create_dir_all(sandbox.path(&format!("nix/store/{name}/bin"))).unwrap();
	}
	let profile = sandbox.link("profile", "nix/store/aaa-x");
	sandbox.search_in(&["profile/bin"]);
	let one = part(&sandbox);
	sandbox.search_in(&["nix/store/aaa-x/bin"]);
	assert_eq!(part(&sandbox), one);
	fs::remove_file(profile).unwrap();
	drop(sandbox.link("profile", "nix/store/bbb-x"));
	sandbox.search_in(&["profile/bin"]);
	assert_ne!(part(&sandbox), one);
}

#[test]
fn folder_that_appears_counts_from_the_next_run() {
	let mut sandbox = Sandbox::new();
	sandbox.search_in(&["absent", "bin"]);
	let one = part(&sandbox);
	fs::create_dir_all(sandbox.path("absent")).unwrap();
	assert_eq!(part(&sandbox), one);
	sandbox.now += SignedDuration::from_secs(1);
	assert_ne!(part(&sandbox), one);
}

#[test]
fn dev_shell_hides_the_path_of_the_caller() {
	let mut sandbox = Sandbox::new();
	fs::create_dir_all(sandbox.path("shell")).unwrap();
	sandbox.shell_with(&["shell"], &[]);
	let one = part(&sandbox);
	sandbox.search_in(&["home", "bin"]);
	assert_eq!(part(&sandbox), one);
}
