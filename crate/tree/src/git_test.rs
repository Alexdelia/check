use std::path::Path;

use capture::test_support::ScriptedCapture;

use crate::test_support::Repository;
use crate::{Git, ObjectFormat};

const fn is_sync<T>(_: &T)
where
	T: Sync,
{
}

#[test]
fn call_answers_and_names_a_failure() {
	let repository = Repository::new();
	let git = repository.git();
	is_sync(&git);
	assert_eq!(
		git.call(&["rev-parse", "--is-inside-work-tree"])
			.unwrap()
			.text(),
		"true"
	);
	let error = git.call(&["rev-parse", "--verify", "gone"]).unwrap_err();
	assert_eq!(
		error.to_string(),
		"`git rev-parse --verify gone` failed: fatal: Needed a single revision"
	);
}

#[test]
fn call_keeps_the_configuration_of_the_user() {
	let repository = Repository::new();
	repository.run(&["config", "core.hooksPath", "my-hook"]);
	let git = repository.git();
	let answer = git.call(&["config", "--get", "core.hooksPath"]).unwrap();
	assert_eq!(answer.text(), "my-hook");
}

#[test]
fn call_ignores_inherited_repository_variables() {
	let other = Repository::new();
	let repository = Repository::new();
	repository.write("file", "1");
	let head = repository.commit_id("one");
	let hostile = repository
		.fresh_capture()
		.inheriting("GIT_DIR", other.path(".git"))
		.inheriting("GIT_INDEX_FILE", "/nowhere/index")
		.inheriting("GIT_WORK_TREE", other.root())
		.inheriting("GIT_LITERAL_PATHSPECS", "1");
	let known = repository.git();
	let git = Git::new(
		&hostile,
		known.format(),
		known.git_dir().to_path_buf(),
		known.common_dir().to_path_buf(),
		known.root().map(Path::to_path_buf),
	);
	assert_eq!(git.head().unwrap(), Some(head));
	assert_eq!(
		git.worktree_tree().unwrap().tree,
		repository.worktree_tree()
	);
	assert_eq!(git.index_tree(None).unwrap(), repository.worktree_tree());
}

#[test]
fn missing_git_is_an_error_naming_the_command() {
	let capture = ScriptedCapture::default();
	let git = Git::new(
		&capture,
		ObjectFormat::Sha1,
		"/work/.git".into(),
		"/work/.git".into(),
		Some("/work".into()),
	);
	let error = git.head().unwrap_err();
	assert!(error.to_string().starts_with("cannot run `git rev-parse"));
	assert!(format!("{git:?}").contains("/work/.git"));
}
