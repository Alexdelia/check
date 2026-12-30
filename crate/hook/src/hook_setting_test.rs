use std::path::{Path, PathBuf};

use crate::test_support::{HookSandbox, PROGRAM};
use crate::{HookSetting, HookState};

const SETTING: &str = "dx/it's\nhere.toml";

fn install(sandbox: &HookSandbox, setting: Option<&str>) {
	drop(
		sandbox
			.directory()
			.install(Path::new(PROGRAM), setting.map(Path::new))
			.unwrap(),
	);
}

#[test]
fn setting_is_read_back_from_the_scripts() {
	let sandbox = HookSandbox::new();
	assert_eq!(sandbox.directory().setting(), HookSetting::NotInstalled);
	sandbox.write("pre-commit", "#!/bin/sh\nconfig='other'\n", 0o755);
	assert_eq!(sandbox.directory().setting(), HookSetting::NotInstalled);

	install(&sandbox, None);
	assert_eq!(sandbox.directory().setting(), HookSetting::Default);

	install(&sandbox, Some(SETTING));
	let found = sandbox.directory().setting();
	assert_eq!(found, HookSetting::Given(PathBuf::from(SETTING)));
	assert_eq!(found.given(), Some(PathBuf::from(SETTING)));
}

#[test]
fn hook_with_another_setting_is_outdated() {
	let sandbox = HookSandbox::new();
	install(&sandbox, Some(SETTING));
	let state = |setting: Option<&str>| {
		let status_list = sandbox
			.directory()
			.status(Path::new(PROGRAM), setting.map(Path::new))
			.unwrap();
		let state = status_list[0].state;
		assert!(status_list.iter().all(|status| status.state == state));
		state
	};

	assert_eq!(state(Some(SETTING)), HookState::Current);
	assert_eq!(state(Some("other.toml")), HookState::Outdated);
	assert_eq!(state(None), HookState::Outdated);
}
