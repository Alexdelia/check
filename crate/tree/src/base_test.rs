use crate::test_support::Repository;
use crate::{Base, Git, GitError, ObjectId};

fn base(repository: &Repository, configured: Option<&str>) -> Result<Option<Base>, GitError> {
	let head = repository.answer(&["rev-parse", "HEAD"]);
	let id = ObjectId::parse(head.as_bytes()).unwrap();
	repository.git().base(configured, &id)
}

fn expected(commit: ObjectId, name: &str) -> Base {
	Base {
		commit,
		name: name.to_owned(),
	}
}

fn track(repository: &Repository, name: &str, commit: &ObjectId) {
	repository.run(&[
		"update-ref",
		&format!("refs/remotes/origin/{name}"),
		&commit.to_string(),
	]);
}

#[test]
fn branch_cut_from_an_unpushed_main_is_compared_to_local_main() {
	let repository = Repository::new();
	let pushed = repository.commit_id("pushed");
	track(&repository, "main", &pushed);
	let unpushed = repository.commit_id("unpushed");
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	repository.commit("work");
	assert_eq!(
		base(&repository, None).unwrap(),
		Some(expected(unpushed, "origin/main"))
	);
	assert_eq!(
		base(&repository, Some("origin/main")).unwrap(),
		Some(expected(pushed, "origin/main"))
	);
}

#[test]
fn branch_ahead_of_a_stale_local_main_is_compared_to_the_remote() {
	let repository = Repository::new();
	repository.commit("old");
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	let fetched = repository.commit_id("fetched");
	track(&repository, "main", &fetched);
	repository.commit("work");
	assert_eq!(
		base(&repository, None).unwrap(),
		Some(expected(fetched, "origin/main"))
	);
}

#[test]
fn remote_head_is_shown_as_its_target() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	track(&repository, "develop", &first);
	repository.run(&[
		"symbolic-ref",
		"refs/remotes/origin/HEAD",
		"refs/remotes/origin/develop",
	]);
	assert_eq!(
		base(&repository, None).unwrap(),
		Some(expected(first, "origin/develop"))
	);
}

#[test]
fn local_master_is_a_base_even_when_a_tag_has_its_name() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	repository.run(&["branch", "--move", "master"]);
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	repository.commit("two");
	repository.run(&["tag", "master"]);
	assert_eq!(
		base(&repository, None).unwrap(),
		Some(expected(first, "master"))
	);
}

#[test]
fn configured_branch_wins_over_a_tag_of_its_name() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	track(&repository, "main", &first);
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	repository.commit("two");
	for name in ["main", "origin/main"] {
		repository.run(&["tag", name]);
		assert_eq!(
			base(&repository, Some(name)).unwrap(),
			Some(expected(first, name))
		);
	}
}

#[test]
fn configured_base_may_be_any_revision() {
	let repository = Repository::new();
	let first = repository.commit_id("one");
	repository.run(&["tag", "release"]);
	repository.commit("two");
	for name in ["release", "HEAD~1", "refs/heads/main~1", &first.to_string()] {
		assert_eq!(
			base(&repository, Some(name)).unwrap(),
			Some(expected(first, name))
		);
	}
}

#[test]
fn shallow_clone_without_the_common_ancestor_has_no_base() {
	let origin = Repository::new();
	origin.commit("old");
	origin.run(&["branch", "feature"]);
	origin.commit("main");
	origin.run(&["switch", "--quiet", "feature"]);
	origin.commit("work");
	origin.run(&["switch", "--quiet", "main"]);
	let shallow = origin.outside("shallow");
	origin.run(&[
		"clone",
		"--quiet",
		"--depth=1",
		"--no-single-branch",
		&format!("file://{root}", root = origin.root().display()),
		shallow.to_str().unwrap(),
	]);
	let git = Git::discover(origin.capture(), &shallow).unwrap().unwrap();
	let head = git.commit("origin/feature").unwrap().unwrap();
	assert_eq!(git.base(None, &head).unwrap(), None);
	origin.run_in(&shallow, &["fetch", "--quiet", "--unshallow"]);
	assert!(git.base(None, &head).unwrap().is_some());
}

#[test]
fn no_candidate_or_no_common_ancestor_is_none() {
	let repository = Repository::new();
	repository.commit("one");
	repository.run(&["switch", "--quiet", "--orphan", "feature"]);
	repository.commit("unrelated");
	assert_eq!(base(&repository, None).unwrap(), None);
	repository.run(&["branch", "--delete", "--force", "main"]);
	assert_eq!(base(&repository, None).unwrap(), None);
}

#[test]
fn configured_base_that_does_not_exist_is_named() {
	let repository = Repository::new();
	let head = repository.commit_id("one");
	let error = repository
		.git()
		.base(Some("origin/gone"), &head)
		.unwrap_err();
	assert_eq!(error.to_string(), "base `origin/gone` is not a commit");
}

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
	track(&repository, "trunk/one", &first);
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
	track(&repository, "main", &first);
	assert_conventional();
}
