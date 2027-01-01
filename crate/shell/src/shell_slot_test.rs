use std::io::ErrorKind;

use tempfile::TempDir;

use crate::shell_slot::ShellSlot;

#[test]
fn first_free_slot_is_taken_so_a_lonely_run_always_gets_the_same() {
	let folder = TempDir::new().unwrap();
	let free = || ShellSlot::free(folder.path(), "key").unwrap();

	let first = free();
	let second = free();
	assert_eq!(first.key(), "key");
	assert_eq!(second.key(), "key-1");
	first.end();
	assert_eq!(free().key(), "key");
	second.end();
	let refused = ShellSlot::free(&folder.path().join("gone"), "key").err();
	assert_eq!(refused.unwrap().kind(), ErrorKind::NotFound);
}
