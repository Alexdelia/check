use std::fs;

use crate::test_support::Repository;

#[test]
fn tree_of_a_commit_is_asked_once() {
	let repository = Repository::new();
	repository.write("folder/file", "1");
	repository.write("odd\nname", "1");
	repository.set_mode("folder/file", 0o755);
	let commit = repository.commit_id("one");
	let folder = repository.outside("cache/tree");
	let git = repository.git();
	let wanted = git.resolved_tree(&commit).unwrap();
	assert_eq!(git.resolved_tree_known(&commit, &folder).unwrap(), wanted);
	let before = repository.capture().call_list().len();
	assert_eq!(git.resolved_tree_known(&commit, &folder).unwrap(), wanted);
	assert_eq!(repository.capture().call_list().len(), before);
}

#[test]
fn broken_memory_is_asked_again() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let folder = repository.outside("cache/tree");
	let git = repository.git();
	let wanted = git.resolved_tree_known(&commit, &folder).unwrap();
	fs::write(folder.join(commit.to_string()), "broken").unwrap();
	assert_eq!(git.resolved_tree_known(&commit, &folder).unwrap(), wanted);
	repository.write("file", "2");
	let other = repository.commit_id("two");
	assert_eq!(
		git.resolved_tree_known(&other, &folder).unwrap(),
		git.resolved_tree(&other).unwrap()
	);
}
