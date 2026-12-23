use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use capture::{Call, Captured};

use crate::GitError;

fn call() -> Call {
	Call::new("git", "/work").argument_list([
		"--git-dir=/work/.git",
		"--work-tree=/work",
		"status",
		"-z",
	])
}

fn failure(code: Option<i32>, stderr: &str) -> String {
	GitError::failed(
		&call(),
		&Captured {
			code,
			stderr: stderr.as_bytes().to_vec(),
			stdout: Vec::new(),
		},
	)
	.to_string()
}

#[test]
fn failure_shows_the_first_reason_git_gives() {
	assert_eq!(
		failure(Some(128_i32), "fatal: bad thing.\nhint: more\n"),
		"`git status -z` failed: fatal: bad thing"
	);
	assert_eq!(
		failure(
			Some(1_i32),
			"warning: noise\nhint: noise\nerror: real\nfatal: last"
		),
		"`git status -z` failed: error: real"
	);
	assert_eq!(
		failure(Some(1_i32), "warning: only this"),
		"`git status -z` failed: warning: only this"
	);
}

#[test]
fn silent_failure_shows_how_git_ended() {
	assert_eq!(
		failure(Some(3_i32), ""),
		"`git status -z` failed: exit code 3"
	);
	assert_eq!(
		failure(None, " \n"),
		"`git status -z` failed: killed by a signal"
	);
}

#[test]
fn every_other_error_is_1_line_naming_its_subject() {
	let denied = || io::Error::from(ErrorKind::PermissionDenied);
	for (error, expected) in [
		(
			GitError::file(Path::new("a\nb"), denied()),
			"`a\\nb`: permission denied",
		),
		(
			GitError::output(&call()),
			"`git status -z` printed an unexpected answer",
		),
		(
			GitError::spawn(&call(), denied()),
			"cannot run `git status -z`: permission denied",
		),
		(
			GitError::refused(&call(), "no"),
			"`git status -z` failed: no",
		),
		(
			GitError::UnknownBase {
				name: "origin/gone".to_owned(),
			},
			"base `origin/gone` is not a commit",
		),
		(
			GitError::Unmerged {
				path: PathBuf::from("a file"),
			},
			"`a file` is not merged",
		),
		(
			GitError::WithoutWorktree {
				git_dir: PathBuf::from("/bare"),
			},
			"`/bare` has no worktree",
		),
	] {
		assert_eq!(error.to_string(), expected);
	}
}
