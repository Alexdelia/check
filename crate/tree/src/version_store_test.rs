use std::fs;
use std::path::Path;

use crate::test_support::{Repository, file, tree_of};
use crate::{is_in_version_store, plain_tree};

const FOLDER_LIST: [&str; 9] = [
	".bzr", ".git", ".hg", ".jj", ".pijul", ".sl", ".svn", "CVS", "_darcs",
];
const FILE_LIST: [&str; 3] = [".fslckout", ".git", "_FOSSIL_"];

#[test]
fn store_of_a_version_control_system_is_known_by_its_name_at_any_depth() {
	for folder in FOLDER_LIST {
		for path in [
			format!("{folder}/a"),
			format!("{folder}/deep/a"),
			format!("sub/{folder}/a"),
		] {
			assert!(is_in_version_store(Path::new(&path)), "{path}");
		}
	}
	for name in FILE_LIST {
		assert!(is_in_version_store(Path::new(name)), "{name}");
		assert!(is_in_version_store(&Path::new("sub").join(name)), "{name}");
	}
	for path in [
		"",
		".github/a",
		".gitignore",
		".hgignore",
		"CVS",
		"cvs/a",
		"sub/.jjconfig",
		"svn/a",
	] {
		assert!(!is_in_version_store(Path::new(path)), "{path}");
	}
}

#[test]
fn worktree_without_git_never_shows_a_store() {
	let repository = Repository::new();
	fs::remove_dir_all(repository.path(".git")).unwrap();
	for folder in FOLDER_LIST {
		repository.write(&format!("{folder}/a"), "1");
		repository.write(&format!("sub/{folder}/deep/a"), "1");
	}
	repository.write("linked/.git", "gitdir: elsewhere\n");
	repository.write(".fslckout", "1");
	repository.write("sub/kept", "1");
	repository.write("name/CVS", "1");

	assert_eq!(
		plain_tree(repository.root()).unwrap(),
		tree_of(&[("name/CVS", file("1")), ("sub/kept", file("1"))])
	);
}

#[test]
fn git_shows_the_store_of_another_system_only_when_it_tracks_it() {
	let repository = Repository::new();
	repository.write(".hg/tracked", "1");
	repository.commit("everything was added");
	repository.write(".hg/untracked", "1");
	repository.write("sub/.svn/entries", "1");
	repository.write("sub/kept", "1");

	let listing = repository.git().worktree_tree().unwrap();

	assert_eq!(
		listing.tree,
		tree_of(&[(".hg/tracked", file("1")), ("sub/kept", file("1"))])
	);
	assert_eq!(
		listing.untracked_set.into_iter().collect::<Vec<_>>(),
		[Path::new("sub/kept")]
	);
}
