use std::collections::BTreeSet;
use std::path::Path;

use crate::test_support::Repository;
use crate::{HELD_DRAFT_SUFFIX, draft_owner, draft_prefix, plain_tree};

#[test]
fn only_a_whole_draft_name_has_an_owner() {
	let draft = format!("{prefix}a1B2c3", prefix = draft_prefix(12));
	assert_eq!(draft_owner(draft.as_bytes()), Some("12"));
	assert_eq!(
		draft_owner(format!("{draft}{HELD_DRAFT_SUFFIX}").as_bytes()),
		Some("12")
	);
	for name in [
		".check-",
		".check--abcdef",
		".check-12-abcde",
		".check-12-abcdefg",
		".check-12-abcdef.txt",
		".check-1x-abcdef",
		"check-12-abcdef",
	] {
		assert_eq!(draft_owner(name.as_bytes()), None, "{name}");
	}
}

#[test]
fn draft_is_in_no_listing_until_it_is_tracked() {
	let repository = Repository::new();
	repository.write("sub/.check-12-abcdef", "tracked");
	repository.commit("one");
	repository.write(".check-12-abcdef", "draft");
	repository.write("sub/.check-12-fedcba.held", "draft");
	repository.write("sub/.check-list", "1");
	let listing = repository.git().worktree_tree().unwrap();
	let path_list: Vec<&Path> = listing.tree.iter().map(|(path, _)| path).collect();
	assert_eq!(
		path_list,
		[
			Path::new("sub/.check-12-abcdef"),
			Path::new("sub/.check-list")
		]
	);
	assert_eq!(
		listing.untracked_set,
		BTreeSet::from(["sub/.check-list".into()])
	);
	let plain = plain_tree(repository.root()).unwrap();
	let plain_list: Vec<&Path> = plain.iter().map(|(path, _)| path).collect();
	assert_eq!(plain_list, [Path::new("sub/.check-list")]);
}
