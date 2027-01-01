use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use once::Key;

use crate::test_support::{NOW, Scratch, key};
use crate::{CheckMemory, Recall};

fn keep(memory: &mut CheckMemory, unit: &str, finding_list: &[&str]) {
	let finding_set: BTreeSet<Key> = finding_list.iter().map(|name| key(name)).collect();
	memory.keep_left_out(&key(unit), &finding_set, NOW).unwrap();
	memory.keep_pass(&[key(unit)], NOW).unwrap();
}

fn lose_every_value(folder: &Path) {
	for entry in fs::read_dir(folder).unwrap() {
		let path = entry.unwrap().path();
		if path.ends_with("ledger") {
			continue;
		}
		if path.is_dir() {
			lose_every_value(&path);
		} else {
			fs::remove_file(path).unwrap();
		}
	}
}

#[test]
fn finding_that_2_units_left_out_counts_once() {
	let scratch = Scratch::new();
	let store = scratch.store();
	let unit_list = [key("one"), key("two")];
	let count = || store.left_out_set(&unit_list, NOW).unwrap().len();
	assert_eq!(count(), 0);
	let mut memory = scratch.memory();
	keep(&mut memory, "one", &[]);
	assert_eq!(count(), 0);
	keep(&mut memory, "one", &["a", "b"]);
	keep(&mut memory, "two", &["b", "c"]);
	assert_eq!(count(), 3);
	assert_eq!(store.left_out_set(&unit_list[..1], NOW).unwrap().len(), 2);
	keep(&mut memory, "one", &[]);
	assert_eq!(count(), 2);
	for unit in unit_list {
		assert_eq!(scratch.memory().recall(&unit, NOW).unwrap(), Recall::Passed);
	}
}

#[test]
fn pass_whose_left_out_findings_are_lost_is_no_pass() {
	let scratch = Scratch::new();
	let mut memory = scratch.memory();
	keep(&mut memory, "one", &["a"]);
	keep(&mut memory, "two", &[]);
	lose_every_value(&scratch.folder());
	for (unit, expected) in [("one", Recall::Unknown), ("two", Recall::Passed)] {
		assert_eq!(
			scratch.memory().recall(&key(unit), NOW).unwrap(),
			expected,
			"{unit}"
		);
	}
	keep(&mut scratch.memory(), "one", &[]);
	assert_eq!(
		scratch.memory().recall(&key("one"), NOW).unwrap(),
		Recall::Passed
	);
}
