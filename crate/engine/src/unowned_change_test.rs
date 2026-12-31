use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::unowned_change::UnownedChange;

fn path_set(name_list: &[&str]) -> BTreeSet<PathBuf> {
	name_list.iter().map(PathBuf::from).collect()
}

#[test]
fn files_that_changed_beside_the_same_checks_share_a_line() {
	let mut change = UnownedChange::default();
	change.add(&path_set(&["a", "b c", "d"]), "lint", true);
	change.add(&path_set(&["a", "b c"]), "test", true);
	change.add(&path_set(&["a"]), "test", true);

	assert_eq!(
		change.message_list(),
		[
			"d changed while lint ran: judged again",
			"a, b c changed while lint, test ran: judged again",
		]
	);
}

#[test]
fn file_that_a_check_is_blamed_for_is_not_told_again() {
	let mut change = UnownedChange::default();
	change.add(&path_set(&["index", "note"]), "lint", true);
	change.settle(&path_set(&["index"]));

	assert_eq!(
		change.message_list(),
		["note changed while lint ran: judged again"]
	);
}

#[test]
fn a_long_list_is_cut_with_its_count() {
	let mut change = UnownedChange::default();
	change.add(
		&path_set(&["1", "2", "3", "4", "5", "6", "7"]),
		"lint",
		true,
	);

	assert_eq!(
		change.message_list(),
		["1, 2, 3, 4, 5 +2 changed while lint ran: judged again"]
	);
}

#[test]
fn file_that_is_known_to_be_no_matter_of_the_check_is_told_without_a_second_run() {
	let mut change = UnownedChange::default();
	change.add(&path_set(&["note"]), "lint", false);

	assert_eq!(change.message_list(), ["note changed while lint ran"]);
}
