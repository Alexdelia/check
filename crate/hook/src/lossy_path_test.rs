use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::{HookAction, HookChange, HookEvent, HookState, HookStatus};

fn path() -> PathBuf {
	PathBuf::from(OsStr::from_bytes(b"/hook/\xff"))
}

#[test]
fn change_with_a_path_out_of_utf8_is_serialized() {
	let change = HookChange {
		action: HookAction::KeptAside,
		event: HookEvent::PrePush,
		path: path(),
		warning: None,
	};
	assert_eq!(
		serde_json::to_string(&change).unwrap(),
		"{\"action\":\"kept-aside\",\"event\":\"pre-push\",\"path\":\"/hook/\u{fffd}\",\"warning\":null}"
	);
}

#[test]
fn status_with_a_path_out_of_utf8_is_serialized() {
	let status = HookStatus {
		event: HookEvent::CommitMsg,
		path: path(),
		state: HookState::Outdated,
		warning: None,
	};
	assert_eq!(
		serde_json::to_string(&status).unwrap(),
		"{\"event\":\"commit-msg\",\"path\":\"/hook/\u{fffd}\",\"state\":\"outdated\",\"warning\":null}"
	);
}
