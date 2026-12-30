use std::os::unix::fs::symlink;
use std::path::Path;

use crate::HookEvent;
use crate::test_support::{HookSandbox, PROGRAM};

const FOREIGN: &str = "#!/bin/sh\nexit 1\n";
const OWN: &str = "#!/bin/sh\n# check hook v1\n";

fn status_warning(sandbox: &HookSandbox, event: HookEvent) -> String {
	sandbox
		.directory()
		.status(Path::new(PROGRAM), None)
		.unwrap()
		.into_iter()
		.find(|status| status.event == event)
		.unwrap()
		.warning
		.unwrap_or_default()
}

fn warning(pre_merge_commit: &str) -> String {
	let sandbox = HookSandbox::new();
	for name in ["pre-commit", "pre-merge-commit", "pre-push"] {
		sandbox.write(name, OWN, 0o755);
	}
	sandbox.write("pre-commit.legacy", FOREIGN, 0o755);
	sandbox.write(
		"pre-merge-commit.legacy",
		&format!("#!/bin/sh\n{pre_merge_commit}\n"),
		0o755,
	);
	assert_eq!(status_warning(&sandbox, HookEvent::PreCommit), "");
	status_warning(&sandbox, HookEvent::PreMergeCommit)
}

#[test]
fn every_way_to_call_another_hook_is_warned_about() {
	for call in [
		"exec \"$GIT_DIR/hooks/pre-commit\"",
		"exec \"$(dirname \"$0\")/pre-commit\" \"$@\"",
		"\"$directory/\"pre-commit",
		".git/hooks/pre-commit; exit",
		"git hook run --ignore-missing pre-commit",
	] {
		assert!(warning(call).contains("pre-commit"), "{call}");
	}
}

#[test]
fn other_text_is_not_warned_about() {
	for text in [
		"echo mine",
		"# see .git/hooks/pre-commit",
		"/usr/bin/pre-commit run",
		"echo pre-commit",
		"./hooks/pre-commit-lint",
		"./hooks/pre-commit.legacy",
		"./hooks/pre-merge-commit",
		"./hooks/pre-push",
		"cd \"$(dirname \"$0\")\"",
	] {
		assert_eq!(warning(text), "", "{text}");
	}
}

#[test]
fn script_that_reads_its_own_name_is_warned_about() {
	for text in ["case ${0##*/} in", "case $(basename \"$0\") in"] {
		assert!(warning(text).contains("reads its own name"));
	}
}

#[test]
fn install_and_status_say_the_same_warning() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit", FOREIGN, 0o755);
	sandbox.write(
		"pre-merge-commit",
		"#!/bin/sh\nexec .git/hooks/pre-commit $(basename $0)\n",
		0o755,
	);
	let event = HookEvent::PreMergeCommit;
	assert_eq!(status_warning(&sandbox, event), "");
	let expected = format!(
		"{legacy} calls the pre-commit hook, now a check hook that passes there without running pre-commit.legacy: call pre-commit.legacy instead and reads its own name, which now ends with .legacy: make sure it still does its work",
		legacy = sandbox.path("pre-merge-commit.legacy").display()
	);
	for _turn in ["written", "kept"] {
		let change_list = sandbox
			.directory()
			.install(Path::new(PROGRAM), None)
			.unwrap();
		let change = change_list
			.into_iter()
			.find(|change| change.event == event)
			.unwrap();
		assert_eq!(change.warning.as_ref(), Some(&expected));
	}
	assert_eq!(status_warning(&sandbox, event), expected);
}

#[test]
fn link_to_another_hook_loses_nothing_and_is_not_warned_about() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-commit", "#!/bin/sh\n.git/hooks/pre-commit\n", 0o755);
	symlink("pre-commit", sandbox.path("pre-merge-commit")).unwrap();
	drop(
		sandbox
			.directory()
			.install(Path::new(PROGRAM), None)
			.unwrap(),
	);
	assert_eq!(status_warning(&sandbox, HookEvent::PreMergeCommit), "");
}

#[test]
fn legacy_beside_a_hook_of_somebody_else_is_not_warned_about() {
	let sandbox = HookSandbox::new();
	sandbox.write("pre-push", FOREIGN, 0o755);
	sandbox.write("pre-push.legacy", "#!/bin/sh\necho ${0##*/}\n", 0o755);
	assert_eq!(status_warning(&sandbox, HookEvent::PrePush), "");
	sandbox.write("pre-push", OWN, 0o755);
	assert_ne!(status_warning(&sandbox, HookEvent::PrePush), "");
}
