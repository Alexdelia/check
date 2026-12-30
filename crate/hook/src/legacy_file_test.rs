use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::HookEvent;
use crate::test_support::{HookSandbox, PROGRAM};

const FOREIGN: &str = "#!/bin/sh\necho mine\n";
const OWN: &str = "#!/bin/sh\n# check hook v1\nexit 0\n";

fn found(sandbox: &HookSandbox) -> bool {
	let legacy = sandbox.directory().legacy(HookEvent::PreCommit);
	if let Some(path) = legacy.as_ref() {
		assert_eq!(path, &sandbox.path("pre-commit.legacy"));
	}
	legacy.is_some()
}

#[test]
fn executable_legacy_of_the_event_is_found() {
	let sandbox = HookSandbox::new();
	assert!(!found(&sandbox));
	sandbox.write("pre-commit.legacy", FOREIGN, 0o755);
	assert!(found(&sandbox));
	assert_eq!(sandbox.directory().legacy(HookEvent::PrePush), None);
}

#[test]
fn executable_legacy_that_cannot_be_read_is_found() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit.legacy", FOREIGN, 0o111);
	assert!(found(&sandbox));
}

#[test]
fn legacy_git_would_not_run_is_ignored() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit.legacy", FOREIGN, 0o644);
	assert!(!found(&sandbox));
	fs::remove_file(sandbox.path("pre-commit.legacy")).unwrap();
	fs::create_dir_all(sandbox.path("pre-commit.legacy")).unwrap();
	assert!(!found(&sandbox));
}

#[test]
fn legacy_that_starts_check_again_is_ignored() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit.legacy", OWN, 0o755);
	assert!(!found(&sandbox));
	fs::remove_file(sandbox.path("pre-commit.legacy")).unwrap();
	sandbox.write("elsewhere", OWN, 0o755);
	symlink("elsewhere", sandbox.path("pre-commit.legacy")).unwrap();
	assert!(!found(&sandbox));
}

#[test]
fn legacy_that_links_to_another_event_is_the_legacy_of_that_event() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit", FOREIGN, 0o755);
	symlink("pre-commit", sandbox.path("pre-merge-commit")).unwrap();
	symlink(sandbox.path("pre-merge-commit"), sandbox.path("commit-msg")).unwrap();
	drop(
		sandbox
			.directory()
			.install(Path::new(PROGRAM), None)
			.unwrap(),
	);
	for event in [
		HookEvent::CommitMsg,
		HookEvent::PreCommit,
		HookEvent::PreMergeCommit,
	] {
		assert_eq!(
			sandbox.directory().legacy(event),
			Some(sandbox.path("pre-commit.legacy")),
			"{event:?}"
		);
	}
	drop(sandbox.directory().uninstall().unwrap());
	assert_eq!(sandbox.content("commit-msg"), FOREIGN);
}

#[test]
fn legacies_that_link_to_each_other_are_ignored() {
	let sandbox = HookSandbox::new();
	symlink("pre-push", sandbox.path("pre-commit")).unwrap();
	symlink("pre-commit", sandbox.path("pre-push")).unwrap();
	symlink("commit-msg", sandbox.path("commit-msg")).unwrap();
	drop(
		sandbox
			.directory()
			.install(Path::new(PROGRAM), None)
			.unwrap(),
	);
	for event in HookEvent::list() {
		assert_eq!(sandbox.directory().legacy(event), None, "{event:?}");
	}
}
