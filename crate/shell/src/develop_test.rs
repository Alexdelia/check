use std::ffi::{OsStr, OsString};
use std::fs;

use capture::{Call, CallEnv};

use crate::develop::{develop_call, handed_env};
use crate::test_support::{ShellSandbox, environment};
use crate::work_folder::WorkFolder;

fn call(sandbox: &ShellSandbox) -> Call {
	let request = sandbox.request("key");
	let work = WorkFolder::create(&request).unwrap();
	let handed = handed_env(
		&request,
		&work,
		&|_| None,
		environment(&[("HOME", "/home/me")]),
	);
	develop_call(&request, &work, &handed)
}

fn env_list(variable_list: &[(&str, &OsStr)]) -> Vec<CallEnv> {
	variable_list
		.iter()
		.map(|(name, value)| CallEnv {
			name: OsString::from(name),
			value: Some(value.into()),
		})
		.collect()
}

#[test]
fn nix_runs_in_the_root_with_a_built_environment() {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.root().join(".git")).unwrap();
	let hook = sandbox.work().join("hook");
	let parameter = format!("'core.hooksPath={hook}'", hook = hook.display());
	let found = call(&sandbox);
	assert_eq!(found.directory(), sandbox.root());
	assert!(!found.inherits_env());
	assert_eq!(fs::read_dir(&hook).unwrap().count(), 0);
	assert_eq!(
		found.env_list(),
		env_list(&[
			("TMPDIR", sandbox.work().as_os_str()),
			("GIT_CONFIG_COUNT", OsStr::new("1")),
			("GIT_CONFIG_KEY_0", OsStr::new("core.hooksPath")),
			("GIT_CONFIG_PARAMETERS", OsStr::new(&parameter)),
			("GIT_CONFIG_VALUE_0", hook.as_os_str()),
			("GIT_TERMINAL_PROMPT", OsStr::new("00")),
			("HOME", OsStr::new("/home/me")),
		])
	);
}

#[test]
fn root_without_git_gets_a_private_repository() {
	let sandbox = ShellSandbox::new();
	let repository = sandbox.work().join("git");
	assert_eq!(
		call(&sandbox).env_list()[5..],
		env_list(&[
			("GIT_DIR", repository.as_os_str()),
			("GIT_TERMINAL_PROMPT", OsStr::new("00")),
			("GIT_WORK_TREE", sandbox.root().as_os_str()),
			("HOME", OsStr::new("/home/me")),
		])
	);
}

#[test]
fn argv_enables_flakes_writes_into_files_and_never_the_lock_file() {
	let sandbox = ShellSandbox::new();
	let path = |name: &str| {
		let file = sandbox.directory().join(name);
		file.to_str().unwrap().to_owned()
	};
	let work = |name: &str| sandbox.work().join(name).to_str().unwrap().to_owned();
	assert_eq!(
		call(&sandbox).argv(),
		[
			"bash",
			"-c",
			r#"exec "${@:3}" >"$1" 2>"$2""#,
			"bash",
			&work("output"),
			&work("error"),
			"nix",
			"--extra-experimental-features",
			"nix-command flakes",
			"develop",
			"path:.",
			"--no-update-lock-file",
			"--profile",
			&path("key.profile"),
			"--command",
			"bash",
			"-c",
			r#"command env -0 >|"$1""#,
			"bash",
			&work("environment"),
		]
	);
}

#[test]
fn git_folder_and_attribute_choose_the_flake_reference() {
	let mut sandbox = ShellSandbox::new();
	sandbox.set_attribute(Some("ci"));
	assert_eq!(call(&sandbox).argv()[10], "path:.#ci");
	fs::write(sandbox.root().join(".git"), "gitdir: /elsewhere").unwrap();
	assert_eq!(call(&sandbox).argv()[10], ".#ci");
	sandbox.set_attribute(None);
	assert_eq!(call(&sandbox).argv()[10], ".");
}
