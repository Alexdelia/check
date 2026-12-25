use std::fs;
use std::path::Path;

use capture::test_support::ScriptedCapture;

use crate::test_support::ShellSandbox;
use crate::{ShellRequest, build_env};

const SHELL: [&str; 1] = ["PATH=/tool:/BIN"];

#[test]
fn unusable_directory_is_an_error() {
	let sandbox = ShellSandbox::new();
	let file = sandbox.root().join("flake.nix");
	for (directory, message) in [(file.as_path(), "flake.nix: "), (Path::new(""), ": ")] {
		let request = ShellRequest {
			directory,
			..sandbox.request("key")
		};
		let caller = |name: &str| sandbox.caller(name);
		let error =
			build_env(&ScriptedCapture::default(), &request, &caller, &|_| None).unwrap_err();
		assert!(error.message.contains(message), "{error}");
	}
}

#[test]
fn lock_or_file_that_cannot_be_written_is_an_error() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	let nix = sandbox.nix(&SHELL);
	fs::create_dir_all(sandbox.directory().join("key.draft")).unwrap();
	let draft = sandbox.build(&nix, &request).unwrap_err();
	assert!(draft.message.contains("key.json: "), "{draft}");
	fs::create_dir_all(sandbox.directory().join("key.lock")).unwrap();
	let lock = sandbox.build(&nix, &request).unwrap_err();
	assert!(lock.message.contains("key.lock: "), "{lock}");
}

#[test]
fn result_that_cannot_take_its_place_leaves_no_draft() {
	let sandbox = ShellSandbox::new();
	let nix = sandbox.nix(&SHELL);
	fs::create_dir_all(sandbox.directory().join("key.json/full")).unwrap();
	let error = sandbox.build(&nix, &sandbox.request("key")).unwrap_err();
	assert!(error.message.contains("key.json: "), "{error}");
	assert_eq!(sandbox.name_list(), ["key.json"]);
}

#[test]
fn blocked_temporary_folder_is_an_error() {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.directory()).unwrap();
	fs::write(sandbox.directory().join("key.tmp"), "").unwrap();
	let capture = ScriptedCapture::default();
	let error = sandbox
		.build(&capture, &sandbox.request("key"))
		.unwrap_err();
	assert!(error.message.contains("key.tmp: "), "{error}");
	assert_eq!(capture.call_list(), Vec::new());
}
