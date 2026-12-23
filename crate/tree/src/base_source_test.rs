use crate::test_support::Repository;
use crate::{Base, BaseSource, GitError, ObjectId};

fn base(
	repository: &Repository,
	configured: Option<&str>,
	source: BaseSource,
) -> Result<Option<Base>, GitError> {
	repository
		.git()
		.base(configured, &repository.head(), source)
}

fn expected(commit: ObjectId, name: &str) -> Base {
	Base {
		commit,
		name: name.to_owned(),
	}
}

fn merged_locally() -> (Repository, ObjectId, ObjectId) {
	let repository = Repository::new();
	let pushed = repository.commit_id("pushed");
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	let work = repository.commit_id("work");
	repository.run(&["branch", "--force", "main", "feature"]);
	(repository, pushed, work)
}

#[test]
fn branch_merged_locally_and_not_pushed_is_still_judged() {
	let (repository, pushed, _) = merged_locally();
	repository.track("origin/main", &pushed);
	assert_eq!(
		base(&repository, None, BaseSource::Any).unwrap(),
		Some(expected(pushed, "origin/main"))
	);
	repository.run(&["switch", "--quiet", "main"]);
	repository.commit("later");
	repository.run(&["switch", "--quiet", "feature"]);
	assert_eq!(
		base(&repository, None, BaseSource::Any).unwrap(),
		Some(expected(pushed, "origin/main"))
	);
}

#[test]
fn only_the_local_branch_that_contains_the_work_is_dropped() {
	let (repository, pushed, _) = merged_locally();
	repository.run(&["branch", "master", &pushed.to_string()]);
	assert_eq!(
		base(&repository, None, BaseSource::Any).unwrap(),
		Some(expected(pushed, "master"))
	);
}

#[test]
fn local_branch_that_contains_the_work_stays_without_another_base() {
	let (repository, _, work) = merged_locally();
	assert_eq!(
		base(&repository, None, BaseSource::Any).unwrap(),
		Some(expected(work, "main"))
	);
	repository.run(&["switch", "--quiet", "--orphan", "other"]);
	let unrelated = repository.commit_id("unrelated");
	repository.track("origin/main", &unrelated);
	repository.run(&["switch", "--quiet", "feature"]);
	assert_eq!(
		base(&repository, None, BaseSource::Any)
			.unwrap()
			.map(|found| found.commit),
		Some(work)
	);
}

#[test]
fn work_already_pushed_is_its_own_base() {
	let (repository, _, work) = merged_locally();
	repository.track("origin/main", &work);
	for source in [BaseSource::Any, BaseSource::Remote] {
		assert_eq!(
			base(&repository, None, source).unwrap(),
			Some(expected(work, "origin/main"))
		);
	}
}

#[test]
fn configured_branch_that_contains_the_work_is_never_dropped() {
	let (repository, pushed, work) = merged_locally();
	repository.track("origin/main", &pushed);
	assert_eq!(
		base(&repository, Some("main"), BaseSource::Any).unwrap(),
		Some(expected(work, "main"))
	);
}

#[test]
fn remote_source_ignores_an_unpushed_local_branch() {
	let repository = Repository::new();
	let pushed = repository.commit_id("pushed");
	let unpushed = repository.commit_id("unpushed");
	repository.run(&["switch", "--quiet", "--create", "feature"]);
	repository.commit("work");
	assert_eq!(base(&repository, None, BaseSource::Remote).unwrap(), None);
	repository.track("origin/master", &pushed);
	assert_eq!(
		base(&repository, None, BaseSource::Remote).unwrap(),
		Some(expected(pushed, "origin/master"))
	);
	assert_eq!(
		base(&repository, None, BaseSource::Any)
			.unwrap()
			.map(|found| found.commit),
		Some(unpushed)
	);
}

#[test]
fn configured_base_is_looked_up_among_the_remote_references() {
	let repository = Repository::new();
	let pushed = repository.commit_id("pushed");
	repository.commit("unpushed");
	repository.track("origin/main", &pushed);
	repository.track("fork/main", &pushed);
	repository.track("fork/feat/topic", &pushed);
	repository.run(&[
		"symbolic-ref",
		"refs/remotes/fork/HEAD",
		"refs/remotes/fork/main",
	]);
	for (configured, name) in [
		("main", "origin/main"),
		("origin/main", "origin/main"),
		("refs/heads/main", "origin/main"),
		("refs/remotes/fork/main", "fork/main"),
		("fork", "fork/main"),
		("feat/topic", "fork/feat/topic"),
	] {
		assert_eq!(
			base(&repository, Some(configured), BaseSource::Remote).unwrap(),
			Some(expected(pushed, name)),
			"{configured}"
		);
	}
}

#[test]
fn configured_base_without_a_remote_reference_is_none() {
	let repository = Repository::new();
	repository.commit("one");
	repository.run(&["tag", "release"]);
	let head = repository.answer(&["rev-parse", "HEAD"]);
	repository.run(&["branch", "feat/topic"]);
	repository.track("origin/other/feat/topic", &repository.head());
	for configured in [
		"main",
		"release",
		"HEAD",
		"feat/topic",
		"origin/gone",
		&head,
	] {
		assert_eq!(
			base(&repository, Some(configured), BaseSource::Remote).unwrap(),
			None,
			"{configured}"
		);
	}
}
