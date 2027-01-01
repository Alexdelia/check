use std::path::PathBuf;

use crate::change::Change;
use crate::undo_stack::{Before, UndoStack};

fn group(name_list: &[&str]) -> Vec<Before> {
	name_list
		.iter()
		.map(|name| Before {
			path: PathBuf::from(name),
			state: None,
		})
		.collect()
}

fn path_list(change_list: &[Change]) -> Vec<PathBuf> {
	change_list.iter().flat_map(Change::path_list).collect()
}

#[test]
fn everything_is_undone_from_the_last_to_the_first() {
	let mut stack = UndoStack::default();
	stack.push(group(&["a", "b"]));
	stack.push(group(&["c"]));
	assert_eq!(
		path_list(&stack.undo_all()),
		["c", "b", "a"].map(PathBuf::from)
	);
}

#[test]
fn a_later_edit_of_an_undone_file_is_gone_with_it() {
	let mut stack = UndoStack::default();
	stack.push(group(&["a"]));
	stack.push(group(&["b"]));
	stack.push(group(&["a", "c"]));
	stack.push(group(&["a"]));
	stack.forget(0);
	assert_eq!(stack.count(), 2);
	assert_eq!(stack.path_list(), ["b", "c"].map(PathBuf::from));
	stack.forget(9);
	assert_eq!(stack.count(), 2);
}

#[test]
fn no_edit_is_no_group() {
	let mut stack = UndoStack::default();
	stack.push(Vec::new());
	assert_eq!(stack.count(), 0);
}
