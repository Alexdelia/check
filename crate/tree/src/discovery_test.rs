use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use capture::test_support::ScriptedCapture;
use capture::{Captured, System};

use crate::test_support::{IsolatedCapture, Repository};
use crate::{Git, ObjectFormat};

const QUESTION: [&str; 7] = [
	"git",
	"rev-parse",
	"--show-object-format",
	"--is-inside-work-tree",
	"--git-common-dir",
	"--absolute-git-dir",
	"--show-toplevel",
];

fn bare_parent(repository: &Repository) -> PathBuf {
	let parent = repository.outside("parent");
	fs::create_dir_all(&parent).unwrap();
	let bare = parent.join(".bare");
	repository.run(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);
	fs::write(parent.join(".git"), "gitdir: ./.bare\n").unwrap();
	parent
}

fn scripted(captured: Captured) -> Result<Option<String>, String> {
	let capture = ScriptedCapture::default().answer(&QUESTION, captured);
	Git::discover(&capture, Path::new("/"))
		.map(|found| found.map(|git| format!("{git:?}")))
		.map_err(|error| error.to_string())
}

#[test]
fn repository_is_found_from_a_folder_inside_with_1_call() {
	let repository = Repository::new();
	repository.write("a/b/file", "1");
	let capture = repository.fresh_capture();
	let git = Git::discover(&capture, &repository.path("a/b"))
		.unwrap()
		.unwrap();
	assert_eq!(git.root(), Some(repository.root()));
	assert_eq!(git.git_dir(), repository.path(".git"));
	assert_eq!(git.common_dir(), repository.path(".git"));
	assert_eq!(git.format(), ObjectFormat::Sha1);
	assert_eq!(capture.call_list().len(), 1);
}

#[test]
fn common_folder_is_real_from_a_linked_folder_and_a_hook() {
	let repository = Repository::new();
	repository.write("a/b/file", "1");
	let link = repository.outside("link");
	symlink(repository.path("a/b"), &link).unwrap();
	let git = Git::discover(repository.capture(), &link).unwrap().unwrap();
	assert_eq!(git.common_dir(), repository.path(".git"));
	assert_eq!(git.root(), Some(repository.root()));
	let linked_root = repository.outside("root");
	symlink(repository.root(), &linked_root).unwrap();
	let hook = repository
		.fresh_capture()
		.inheriting("GIT_DIR", linked_root.join(".git"));
	let running = Git::discover(&hook, repository.root()).unwrap().unwrap();
	assert_eq!(running.common_dir(), repository.path(".git"));
	assert_eq!(running.git_dir(), repository.path(".git"));
}

#[test]
fn sha256_repository_is_known() {
	let repository = Repository::with_format("sha256");
	assert_eq!(repository.git().format(), ObjectFormat::Sha256);
}

#[test]
fn linked_worktree_shares_its_common_folder() {
	let repository = Repository::new();
	repository.commit("one");
	let linked = repository.outside("linked\nworktree");
	repository.run(&[
		"worktree",
		"add",
		"--quiet",
		"--detach",
		linked.to_str().unwrap(),
	]);
	let git = Git::discover(repository.capture(), &linked)
		.unwrap()
		.unwrap();
	assert_eq!(git.root(), Some(linked.as_path()));
	assert_eq!(git.common_dir(), repository.path(".git"));
	assert!(git.git_dir().starts_with(repository.path(".git/worktrees")));
	assert!(git.worktree_tree().unwrap().tree.is_empty());
}

#[test]
fn bare_parent_has_no_root() {
	let repository = Repository::new();
	repository.write("file", "1");
	let head = repository.commit_id("one");
	let parent = bare_parent(&repository);
	let git = Git::discover(repository.capture(), &parent)
		.unwrap()
		.unwrap();
	assert_eq!(git.root(), None);
	assert_eq!(git.common_dir(), parent.join(".bare"));
	assert_eq!(git.head().unwrap(), Some(head));
	assert_eq!(git.commit_tree(&head).unwrap().len(), 1);
	let error = git.worktree_tree().unwrap_err().to_string();
	assert!(error.ends_with("has no worktree"), "{error}");
}

#[test]
fn folder_outside_of_any_repository_is_none() {
	let repository = Repository::new();
	let outside = repository.outside("empty");
	fs::create_dir_all(&outside).unwrap();
	let traced = repository.fresh_capture().inheriting("GIT_TRACE", "1");
	for capture in [repository.capture(), &traced] {
		assert!(Git::discover(capture, &outside).unwrap().is_none());
	}
}

#[test]
fn hook_variables_are_seen() {
	let repository = Repository::new();
	let outside = repository.outside("empty");
	fs::create_dir_all(&outside).unwrap();
	let hook = repository
		.fresh_capture()
		.inheriting("GIT_DIR", repository.path(".git"))
		.inheriting("GIT_WORK_TREE", repository.root());
	let git = Git::discover(&hook, &outside).unwrap().unwrap();
	assert_eq!(git.root(), Some(repository.root()));
}

#[test]
fn repository_of_another_owner_is_an_error() {
	let repository = Repository::new();
	let foreign = repository
		.fresh_capture()
		.inheriting("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
	let error = Git::discover(&foreign, repository.root()).unwrap_err();
	assert_eq!(
		error.to_string(),
		"git refuses this repository: it belongs to another user"
	);
	assert_eq!(
		error.help().unwrap(),
		format!(
			"git config --global --add safe.directory {root}",
			root = repository.root().display()
		)
	);
}

#[test]
fn missing_git_is_told() {
	let capture = ScriptedCapture::default().failure(&QUESTION, ErrorKind::NotFound);
	let error = Git::discover(&capture, Path::new("/")).unwrap_err();
	assert_eq!(error.to_string(), "git is not on the PATH");
	assert!(error.help().unwrap().starts_with("install git "));
}

#[test]
fn dangling_git_file_is_an_error() {
	let repository = Repository::new();
	let broken = repository.outside("broken");
	fs::create_dir_all(&broken).unwrap();
	fs::write(broken.join(".git"), "gitdir: /nowhere/at/all\n").unwrap();
	let error = Git::discover(repository.capture(), &broken).unwrap_err();
	assert!(error.to_string().contains(" failed: fatal: "), "{error}");
}

#[test]
fn missing_start_is_an_error() {
	let error = Git::discover(&System, Path::new("/nowhere/at/all")).unwrap_err();
	assert!(
		error.to_string().starts_with("cannot run `git rev-parse"),
		"{error}"
	);
}

#[test]
fn unexpected_answers_are_errors() {
	let answer = |code: i32, stdout: &str, stderr: &str| {
		scripted(Captured {
			code: Some(code),
			stderr: stderr.as_bytes().to_vec(),
			stdout: stdout.as_bytes().to_vec(),
		})
	};
	for stdout in [
		"",
		"\n",
		"sha1\ntrue\n",
		"sha1\ntrue\n/a\n",
		"md5\ntrue\n/a\n/a\n/\n",
		"sha1\ntrue\n/a\n/a\n",
		"sha1\ntrue\n/a\n/a\n/b\n/c\n",
	] {
		let error = answer(0_i32, stdout, "").unwrap_err();
		assert!(error.ends_with("printed an unexpected answer"), "{error}");
	}
	let failed = answer(128_i32, "sha1\ntrue\n/a/.git\n/a/.git\n", "fatal: broken").unwrap_err();
	assert!(failed.ends_with("failed: fatal: broken"), "{failed}");
	let bare = answer(128_i32, "sha1\nfalse\n/a\n/b\n/a\n/b\n", "fatal: bare").unwrap_err();
	assert!(bare.ends_with("printed an unexpected answer"), "{bare}");
}

#[test]
fn capture_of_the_tests_never_reads_the_home_of_the_user() {
	let repository = Repository::new();
	let capture = IsolatedCapture::new(repository.outside("home"));
	let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
	let listed = git
		.call(&["config", "--list", "--show-scope"])
		.unwrap()
		.text();
	assert!(!listed.contains("global") && !listed.contains("system"));
}

#[test]
fn path_that_looks_like_2_paths_is_an_error() {
	let repository = Repository::new();
	let misleading = repository.outside("name\n/below");
	fs::create_dir_all(&misleading).unwrap();
	repository.run_in(&misleading, &["init", "--quiet"]);
	let error = Git::discover(repository.capture(), &misleading).unwrap_err();
	assert!(
		error.to_string().ends_with("printed an unexpected answer"),
		"{error}"
	);
}
