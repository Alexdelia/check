use std::fs;
use std::path::PathBuf;

use crate::test_support::{Repository, SnapshotDirectory, file};
use crate::{ObjectId, Tree};

fn committed(repository: &Repository) -> ObjectId {
	repository.write(".gitattributes", "*.crlf text eol=crlf\n");
	repository.write(".gitignore", "/ignored\n");
	repository.write("a", "1");
	repository.write("b.crlf", "1\n");
	repository.write("folder/c", "1");
	repository.commit_id("one")
}

fn name_list(tree: &Tree, base: &Tree) -> Vec<PathBuf> {
	tree.difference(base).into_iter().collect()
}

#[test]
fn untouched_snapshot_lists_the_files_of_its_tree() {
	let repository = Repository::new();
	let commit = committed(&repository);
	let git = repository.git();
	let snapshot = SnapshotDirectory::new(&repository).open(&repository, &commit);
	let listing = snapshot.listing(&git).unwrap();

	assert_eq!(listing.tree, git.commit_tree(&commit).unwrap());
	assert!(listing.untracked_set.is_empty());
}

#[test]
fn what_a_tool_changed_in_a_snapshot_is_listed() {
	let repository = Repository::new();
	let commit = committed(&repository);
	let git = repository.git();
	let directory = SnapshotDirectory::new(&repository);
	let snapshot = directory.open(&repository, &commit);
	fs::write(directory.file("a"), "2").unwrap();
	fs::write(directory.file("new"), "2").unwrap();
	fs::write(directory.file("ignored"), "2").unwrap();
	fs::remove_file(directory.file("folder/c")).unwrap();
	directory.run(&repository, &["add", "--all"]);
	let listing = snapshot.listing(&git).unwrap();

	assert_eq!(
		name_list(&listing.tree, &git.commit_tree(&commit).unwrap()),
		["a", "folder/c", "new"].map(PathBuf::from)
	);
	assert_eq!(listing.tree.get("a".as_ref()), Some(&file("2")));
	assert_eq!(
		listing.untracked_set.into_iter().collect::<Vec<_>>(),
		[PathBuf::from("new")]
	);
}

#[test]
fn snapshot_that_is_filled_again_holds_its_tree_again() {
	let repository = Repository::new();
	let commit = committed(&repository);
	let git = repository.git();
	let directory = SnapshotDirectory::new(&repository);
	let snapshot = directory.open(&repository, &commit);
	let before = directory.stamp("folder/c");
	fs::write(directory.file("a"), "2").unwrap();
	fs::write(directory.file("new"), "2").unwrap();
	directory.run(&repository, &["add", "--all"]);
	snapshot.fill(&git).unwrap();

	assert_eq!(
		snapshot.listing(&git).unwrap().tree,
		git.commit_tree(&commit).unwrap()
	);
	assert_eq!(directory.stamp("folder/c"), before);
	assert!(!directory.file("new").exists());
}

#[test]
fn file_that_a_tool_writes_again_in_a_snapshot_is_unmoved() {
	let repository = Repository::new();
	let commit = committed(&repository);
	let git = repository.git();
	let directory = SnapshotDirectory::new(&repository);
	let snapshot = directory.open(&repository, &commit);
	let written = fs::read(directory.file("b.crlf")).unwrap();
	assert_eq!(written, b"1\r\n");
	fs::write(directory.file("b.crlf"), written).unwrap();
	fs::write(directory.file("a"), "2").unwrap();

	assert_eq!(
		snapshot
			.unmoved_set(&git, &["a", "b.crlf"].map(PathBuf::from))
			.unwrap(),
		[PathBuf::from("b.crlf")].into()
	);
}
