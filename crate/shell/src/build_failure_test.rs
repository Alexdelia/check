use std::fs;

use crate::test_support::{FakeNix, ShellSandbox};

#[test]
fn stopped_nix_leaves_no_failure_for_the_waiters() {
	let sandbox = ShellSandbox::new();
	let lock = sandbox.directory().join("key.lock");
	for (code, is_shared) in [(Some(1_i32), true), (None, false)] {
		let nix = FakeNix {
			code,
			..FakeNix::failing(1_i32, "error: bad")
		};
		let error = sandbox.build(&nix, &sandbox.request("key")).unwrap_err();
		assert_eq!(error.message, "bad");
		let text = fs::read_to_string(&lock).unwrap_or_default();
		assert_eq!(text.contains("bad"), is_shared, "{text}");
	}
}
