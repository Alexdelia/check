use std::path::PathBuf;

use crate::stopped_hook::stopped_hook_text;
use crate::test_support::HookSandbox;

const FOREIGN: &str = "#!/bin/sh\necho mine\n";
const OWN: &str = "#!/bin/sh\n# check hook v1\nexit 0\n";

fn folder(sandbox: &HookSandbox) -> PathBuf {
	sandbox.directory().path().to_path_buf()
}

#[test]
fn foreign_hooks_of_the_first_folder_that_has_some_are_named() {
	let (empty, team, other) = (HookSandbox::new(), HookSandbox::new(), HookSandbox::new());
	team.write("pre-commit", FOREIGN, 0o755);
	team.write("pre-push", OWN, 0o755);
	team.write("pre-push.legacy", FOREIGN, 0o755);
	other.write("commit-msg", FOREIGN, 0o755);
	assert_eq!(
		stopped_hook_text(
			&[
				"/none".into(),
				folder(&empty),
				folder(&team),
				folder(&other)
			],
			&folder(&empty)
		),
		format!(
			"; the repair stops the hooks {commit}, {push}, unless each is copied to {next}/<event>.legacy first",
			commit = team.path("pre-commit").display(),
			push = team.path("pre-push.legacy").display(),
			next = folder(&empty).display()
		)
	);
}

#[test]
fn hook_that_never_ran_or_goes_on_running_is_not_named() {
	let (next, team) = (HookSandbox::new(), HookSandbox::new());
	next.write("pre-commit", FOREIGN, 0o755);
	team.write("pre-commit", FOREIGN, 0o644);
	team.write("pre-push", OWN, 0o755);
	team.write("pre-push.sample", FOREIGN, 0o755);
	team.write("commit-msg.legacy", FOREIGN, 0o755);
	assert_eq!(
		stopped_hook_text(&[folder(&next), folder(&team)], &folder(&next)),
		""
	);
}
