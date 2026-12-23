use std::ffi::OsString;
use std::path::Path;

use crate::{Call, CallEnv};

#[test]
fn call_keeps_every_part_in_order() {
	let call = Call::new("git", "/work")
		.argument("status")
		.argument_list(["-z", "--porcelain=v2"])
		.env("GIT_OPTIONAL_LOCKS", "0")
		.env_remove("GIT_DIR")
		.with_stdin("input");
	assert_eq!(call.argv(), ["git", "status", "-z", "--porcelain=v2"]);
	assert_eq!(call.directory(), Path::new("/work"));
	assert_eq!(
		call.env_list(),
		[
			CallEnv {
				name: OsString::from("GIT_OPTIONAL_LOCKS"),
				value: Some(OsString::from("0")),
			},
			CallEnv {
				name: OsString::from("GIT_DIR"),
				value: None,
			},
		]
	);
	assert_eq!(call.stdin(), b"input");
	assert!(call.inherits_env());
	assert!(!call.env_clear().inherits_env());
}
