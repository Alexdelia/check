use std::ffi::OsStr;

use crate::search_path::{added_entry_list, entry_list, finds_program};
use crate::test_support::ShellSandbox;

#[test]
fn handed_entries_are_removed_wherever_the_shell_puts_them() {
	for (shell, handed, added) in [
		("/s/b:/s/a://bin://usr", "//bin://usr", vec!["/s/b", "/s/a"]),
		("//usr:/s://bin:/end", "//bin://usr", vec!["/s", "/end"]),
		("//bin", "//bin", vec![]),
		("/s::/t:/s:", "", vec!["/s", "/t"]),
	] {
		assert_eq!(
			added_entry_list(OsStr::new(shell), OsStr::new(handed)),
			added
		);
	}
}

#[test]
fn entry_of_the_shell_is_kept_when_the_caller_has_it_too() {
	assert_eq!(
		added_entry_list(OsStr::new("/s:/git://git://bin"), OsStr::new("//git://bin")),
		["/s", "/git"]
	);
}

#[test]
fn empty_entries_are_dropped() {
	assert_eq!(entry_list(OsStr::new(":/a:")), ["/a"]);
}

#[test]
fn program_is_found_in_any_folder() {
	let sandbox = ShellSandbox::new();
	let path = format!("/nowhere:{root}", root = sandbox.root().display());
	assert!(finds_program(OsStr::new(&path), "flake.nix"));
	assert!(!finds_program(OsStr::new(&path), "nix"));
}
