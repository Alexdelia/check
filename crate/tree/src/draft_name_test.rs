use std::path::Path;

use crate::test_support::Repository;
use crate::{HELD_DRAFT_SUFFIX, draft_prefix, is_draft_name, plain_tree};

#[test]
fn only_a_whole_draft_name_is_one() {
	let draft = format!("{prefix}a1B2c3", prefix = draft_prefix(12));
	assert!(is_draft_name(draft.as_bytes()));
	assert!(is_draft_name(
		format!("{draft}{HELD_DRAFT_SUFFIX}").as_bytes()
	));
	for name in [
		".check-",
		".check--abcdef",
		".check-12-abcde",
		".check-12-abcdefg",
		".check-12-abcdef.txt",
		".check-1x-abcdef",
		"check-12-abcdef",
	] {
		assert!(!is_draft_name(name.as_bytes()), "{name}");
	}
}

#[test]
fn name_alone_hides_no_file() {
	let repository = Repository::new();
	repository.write("kept", "1");
	repository.commit("one");
	repository.write(".check-2024-report", "mine");
	let path = Path::new(".check-2024-report");
	let listing = repository.git().worktree_tree().unwrap();
	assert!(listing.tree.contains(path));
	assert!(listing.untracked_set.contains(path));
	assert!(plain_tree(repository.root()).unwrap().contains(path));
}
