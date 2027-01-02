use std::collections::BTreeSet;
use std::fs;
use std::process;

use tempfile::TempDir;

use crate::watch::child_list::child_list;

#[test]
fn list_that_cannot_be_read_is_not_an_empty_one() {
	let folder = TempDir::new().unwrap();
	for name in ["7", "8"] {
		fs::create_dir_all(folder.path().join(name)).unwrap();
	}
	fs::write(folder.path().join("7/children"), "11 12 ").unwrap();
	let _error = child_list(folder.path()).unwrap_err();
	fs::write(folder.path().join("8/children"), "13 ").unwrap();
	assert_eq!(
		child_list(folder.path()).unwrap(),
		BTreeSet::from([11, 12, 13])
	);
}

#[test]
fn process_that_is_gone_has_no_child() {
	let folder = TempDir::new().unwrap();
	let gone = folder.path().join("task");
	assert_eq!(child_list(&gone).unwrap(), BTreeSet::new());
	let own = format!("/proc/{process}/task", process = process::id());
	assert_eq!(child_list(own.as_ref()).unwrap(), BTreeSet::new());
}
