use workspace::Target;

use crate::unwatched_place::{Separation, separation_help};

fn message(edit_count: usize) -> String {
	Separation {
		cause: "the container forbids it",
		edit_count,
		label: ".venv",
		name: "test",
	}
	.message()
}

#[test]
fn what_cannot_be_kept_apart_is_counted() {
	for (count, expected) in [
		(0, "files change while it runs"),
		(1, "1 edit is not in the commit"),
		(3, "3 edits are not in the commit"),
	] {
		assert_eq!(
			message(count),
			format!(
				"not judged: test needs .venv, {expected}, and a run without a trace \
				 (the container forbids it) cannot keep them apart"
			)
		);
	}
}

#[test]
fn advice_keeps_an_unfinished_merge() {
	let commit = Target::Commit("HEAD".to_owned());
	let index = Target::Index(None);
	assert_eq!(
		separation_help(None, &index),
		"git stash push --keep-index --include-untracked, commit, then git stash pop"
	);
	assert!(separation_help(Some("merge"), &index).starts_with("git stash store "));
	assert!(separation_help(None, &commit).ends_with("then git stash pop --index"));
	assert_eq!(
		separation_help(Some("merge"), &commit),
		"commit the merge first"
	);
}
