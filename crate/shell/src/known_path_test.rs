use std::path::{Path, PathBuf};

use crate::git_folder::GitFolder;
use crate::known_path::known_path_list;
use crate::place::Place;
use crate::test_support::ShellSandbox;

fn place_list(git: &GitFolder) -> Vec<Place> {
	known_path_list(
		Path::new("/a"),
		git,
		&[PathBuf::from("/t/hook")],
		&[PathBuf::from("/t")],
	)
	.into_iter()
	.map(|known| known.place())
	.collect()
}

#[test]
fn common_folder_counts_only_in_a_linked_worktree() {
	let sandbox = ShellSandbox::new();
	let linked = GitFolder::of(&sandbox.add_linked_root("one"));
	assert_eq!(
		place_list(&linked),
		[
			Place::Common,
			Place::Git,
			Place::Hook,
			Place::Root,
			Place::Temporary
		]
	);
	assert_eq!(
		place_list(&GitFolder::plain("/a/.git".into())),
		[Place::Git, Place::Hook, Place::Root, Place::Temporary]
	);
}
