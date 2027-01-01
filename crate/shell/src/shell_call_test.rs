use std::env::consts::ARCH;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use capture::{Call, CallEnv};

use crate::ShellOrigin;
use crate::handed_env::handed_env;
use crate::shell_call::ShellCall;
use crate::test_support::{PROGRAM, ShellSandbox};
use crate::work_folder::WorkFolder;

fn call(sandbox: &ShellSandbox, caller: &[(&str, &str)]) -> Call {
	let request = sandbox.request("key");
	let work = WorkFolder::create(&request).unwrap();
	let value_of = |name: &str| {
		let found = caller.iter().find(|(known, _)| *known == name)?;
		Some(OsString::from(found.1))
	};
	let handed = handed_env(&request, &work, &value_of, sandbox.store());
	ShellCall {
		handed: &handed,
		program: Path::new(PROGRAM),
		request: &request,
		work: &work,
	}
	.call(false)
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

fn word_list(sandbox: &ShellSandbox) -> Vec<String> {
	let argv: Vec<String> = call(sandbox, &[])
		.argv()
		.into_iter()
		.map(|word| word.to_str().unwrap().to_owned())
		.collect();
	let work = |name: &str| sandbox.work().join(name).to_str().unwrap().to_owned();
	let (before, rest) = argv.split_at(4);
	let (middle, after) = rest.split_last_chunk::<3>().unwrap();
	assert_eq!(
		before,
		[PROGRAM, "_environment", &work("output"), &work("error")]
	);
	assert_eq!(*after, [PROGRAM, "_environment", &work("environment")]);
	middle.to_vec()
}

#[test]
fn nix_runs_in_the_root_with_a_built_environment() {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.root().join(".git")).unwrap();
	let hook = sandbox.work().join("hook");
	let parameter = format!("'core.hooksPath={hook}'", hook = hook.display());
	let found = call(&sandbox, &[("HOME", "/home/me"), ("NIX_PATH", "/pinned")]);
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
		call(&sandbox, &[("HOME", "/home/me")]).env_list()[5..],
		env_list(&[
			("GIT_DIR", repository.as_os_str()),
			("GIT_TERMINAL_PROMPT", OsStr::new("00")),
			("GIT_WORK_TREE", sandbox.root().as_os_str()),
			("HOME", OsStr::new("/home/me")),
		])
	);
}

#[test]
fn flake_is_asked_by_name_and_never_writes_the_lock_file() {
	let mut sandbox = ShellSandbox::new();
	let profile = sandbox.directory().join("key.profile");
	assert_eq!(
		word_list(&sandbox),
		[
			"nix",
			"--extra-experimental-features",
			"nix-command flakes",
			"develop",
			&format!("path:.#devShells.{ARCH}-linux.default"),
			"--no-update-lock-file",
			"--profile",
			profile.to_str().unwrap(),
			"--command",
		]
	);
	sandbox.set_attribute(Some("ci"));
	assert_eq!(
		word_list(&sandbox)[4],
		format!("path:.#devShells.{ARCH}-linux.ci")
	);
	fs::write(sandbox.root().join(".git"), "gitdir: /elsewhere").unwrap();
	assert_eq!(
		word_list(&sandbox)[4],
		format!(".#devShells.{ARCH}-linux.ci")
	);
	sandbox.set_attribute(Some("packages.x86_64-linux.own"));
	assert_eq!(word_list(&sandbox)[4], ".#packages.x86_64-linux.own");
}

#[test]
fn nix_file_is_named_from_the_root_and_sees_the_channels() {
	let mut sandbox = ShellSandbox::new();
	sandbox.set_origin(ShellOrigin::NixFile(Some("ci"), Path::new("-odd.nix")));
	assert_eq!(
		word_list(&sandbox)[3..7],
		["develop", "--file", "./-odd.nix", "ci"]
	);
	let found = call(&sandbox, &[("NIX_PATH", "nixpkgs=/pinned")]);
	assert!(
		found
			.env_list()
			.iter()
			.any(|entry| entry.name == "NIX_PATH")
	);
}
