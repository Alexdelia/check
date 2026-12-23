use crate::test_support::Repository;

#[test]
fn default_branch_is_the_configured_one_without_its_remote() {
	let repository = Repository::new();
	repository.commit("one");
	repository.run(&["remote", "add", "up/stream", "/nowhere"]);
	let git = repository.git();
	let is_default =
		|configured: &str, branch: &str| git.is_default_branch(Some(configured), branch).unwrap();
	assert!(is_default("up/stream/develop", "develop"));
	assert!(is_default("develop", "develop"));
	assert!(is_default("feat/base", "feat/base"));
	assert!(is_default("refs/heads/feat/base", "feat/base"));
	assert!(is_default("refs/remotes/up/stream/a/b", "a/b"));
	assert!(!is_default("feat/base", "base"));
	assert!(!is_default("up/stream/develop", "feature"));
}

#[test]
fn default_branch_is_the_target_of_the_remote_head() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	repository.run(&["remote", "add", "origin", "/nowhere"]);
	repository.track("origin/trunk/one", &first);
	repository.run(&[
		"symbolic-ref",
		"refs/remotes/origin/HEAD",
		"refs/remotes/origin/trunk/one",
	]);
	let git = repository.git();
	assert!(git.is_default_branch(None, "trunk/one").unwrap());
	assert!(!git.is_default_branch(None, "main").unwrap());
	assert!(!git.is_default_branch(None, "one").unwrap());
}

#[test]
fn main_and_master_are_default_when_no_remote_head_is_known() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	let git = repository.git();
	let assert_conventional = || {
		assert!(git.is_default_branch(None, "main").unwrap());
		assert!(git.is_default_branch(None, "master").unwrap());
		assert!(!git.is_default_branch(None, "feature").unwrap());
	};
	assert_conventional();
	repository.run(&["remote", "add", "origin", "/nowhere"]);
	repository.track("origin/main", &first);
	assert_conventional();
}
