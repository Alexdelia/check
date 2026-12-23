use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use crate::test_support::ShellSandbox;
use crate::{ShellEnv, cached_env};

fn non_utf8() -> OsString {
	OsString::from_vec(b"\xff=\n".to_vec())
}

#[test]
fn non_utf8_names_values_and_paths_survive() {
	let sandbox = ShellSandbox::new();
	let env = ShellEnv {
		data_path_list: vec![PathBuf::from(non_utf8())],
		path_list: vec![PathBuf::from(non_utf8())],
		variable_map: [(non_utf8(), non_utf8())].into(),
	};
	sandbox.write(&env, &sandbox.request("key"));
	assert_eq!(cached_env(&sandbox.request("key")), Some(env));
}

#[test]
fn file_is_private_and_leaves_no_draft() {
	let sandbox = ShellSandbox::new();
	sandbox.write(&ShellEnv::default(), &sandbox.request("key"));
	assert_eq!(sandbox.name_list(), ["key.json"]);
	let metadata = fs::metadata(sandbox.directory().join("key.json")).unwrap();
	assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
}

#[test]
fn path_that_never_existed_does_not_invalidate() {
	let sandbox = ShellSandbox::new();
	let env = ShellEnv {
		path_list: vec![sandbox.store().join("never-built/bin")],
		..ShellEnv::default()
	};
	sandbox.write(&env, &sandbox.request("key"));
	assert_eq!(cached_env(&sandbox.request("key")), Some(env));
}
