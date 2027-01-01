use std::ffi::OsStr;
use std::fs;

use workspace::Target;

use crate::sandbox::{PLAIN, Sandbox, hooked, worktree};

fn sandbox() -> Sandbox {
	let mut sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	fs::create_dir_all(sandbox.path("pub")).unwrap();
	sandbox.set("PUB_CACHE", sandbox.path("pub"));
	sandbox
}

fn is_known_without_a_terminal(sandbox: &mut Sandbox) -> bool {
	sandbox.has_terminal = false;
	drop(sandbox.caller.variable_map.remove(OsStr::new("PUB_CACHE")));
	let workspace = sandbox.ready(&worktree());
	workspace.caller.variable("PUB_CACHE") == Some(sandbox.path("pub").as_os_str())
}

#[test]
fn run_in_a_terminal_is_remembered() {
	let mut sandbox = sandbox();
	sandbox.has_terminal = true;
	drop(sandbox.ready(&worktree()));
	assert!(is_known_without_a_terminal(&mut sandbox));
}

#[test]
fn run_without_a_terminal_is_not() {
	let mut sandbox = sandbox();
	drop(sandbox.ready(&worktree()));
	assert!(!is_known_without_a_terminal(&mut sandbox));
}

#[test]
fn hook_in_a_terminal_is_not() {
	let mut sandbox = sandbox();
	sandbox.has_terminal = true;
	drop(sandbox.ready(&hooked(None, Target::Index(None))));
	assert!(!is_known_without_a_terminal(&mut sandbox));
}
