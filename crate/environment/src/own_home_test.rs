use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use crate::test_support::{Sandbox, command};
use crate::unusable_home;

fn seen(sandbox: &Sandbox) -> (String, String) {
	let check = command(&["tool"]);
	let home = sandbox.variable_map(&check)[OsStr::new("HOME")].clone();
	(
		home.into_string().unwrap(),
		sandbox.part(&check, "environment HOME"),
	)
}

#[test]
fn home_of_the_caller_is_given_and_keyed() {
	let mut sandbox = Sandbox::new();
	let one = seen(&sandbox);
	assert_eq!(one.0, sandbox.path("home").to_str().unwrap());
	assert_eq!(unusable_home(&sandbox.caller), None);
	sandbox.set("HOME", sandbox.path("work"));
	let other = seen(&sandbox);
	assert_eq!(other.0, sandbox.path("work").to_str().unwrap());
	assert_ne!(one.1, other.1);
}

#[test]
fn home_that_is_not_set_is_the_one_of_the_account() {
	let mut sandbox = Sandbox::new();
	let home = sandbox.path("home");
	sandbox.unset("HOME");
	assert_eq!(seen(&sandbox).0, "/private/home");
	sandbox.caller.account_home = Some(home.clone());
	for value in [None, Some(""), Some("relative")] {
		if let Some(text) = value {
			sandbox.set("HOME", text);
		}
		assert_eq!(seen(&sandbox).0, home.to_str().unwrap());
	}
}

#[test]
fn home_that_holds_no_file_becomes_a_private_one() {
	let mut sandbox = Sandbox::new();
	sandbox.set("HOME", sandbox.path("nowhere"));
	assert_eq!(
		seen(&sandbox),
		("/private/home".to_owned(), "private".to_owned())
	);
	assert_eq!(
		unusable_home(&sandbox.caller),
		Some(sandbox.path("nowhere"))
	);
	let variable_map = sandbox.variable_map(&command(&["tool"]));
	assert_eq!(variable_map[OsStr::new("GIT_CONFIG_GLOBAL")], "/dev/null");
}

#[test]
fn nothing_is_left_in_the_home() {
	let sandbox = Sandbox::new();
	let home = sandbox.path("home");
	let before = fs::metadata(&home).unwrap().modified().unwrap();
	drop(seen(&sandbox));
	assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
	assert_eq!(fs::metadata(&home).unwrap().modified().unwrap(), before);
}

#[test]
fn home_that_can_only_be_read_becomes_a_private_one() {
	let sandbox = Sandbox::new();
	let home = sandbox.path("home");
	fs::set_permissions(&home, Permissions::from_mode(0o555)).unwrap();
	assert_eq!(seen(&sandbox).1, "private");
}
