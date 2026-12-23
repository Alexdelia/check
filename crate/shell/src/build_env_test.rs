use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use capture::test_support::ScriptedCapture;
use capture::{Call, Capture, Captured};
use lockfile::LockFile;

use crate::test_support::{FakeNix, ShellSandbox, environment};
use crate::{ShellEnv, ShellRequest, build_env, cached_env};

const DX: [&str; 5] = [
	"DX_DIR=ROOT/dx",
	"HOME=/home/me",
	"PATH=/tool:/BIN",
	"XDG_DATA_DIRS=/tool/share",
	"out=ROOT/outputs/out",
];

fn dx_env(sandbox: &ShellSandbox) -> ShellEnv {
	let folder = sandbox.root().join("dx");
	ShellEnv {
		data_path_list: vec![PathBuf::from("/tool/share")],
		path_list: vec![PathBuf::from("/tool")],
		variable_map: environment(&[("DX_DIR", folder.to_str().unwrap())]),
	}
}

#[test]
fn environment_is_built_once_under_the_lock_and_stored() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	let saw_lock = AtomicBool::new(false);
	let nix = FakeNix {
		during: Box::new(|| {
			let is_held = LockFile::is_held(&sandbox.directory().join("key.lock")).unwrap();
			saw_lock.store(is_held, Ordering::Relaxed);
		}),
		..sandbox.nix(&DX)
	};
	let env = sandbox.build(&nix, &request).unwrap();
	assert!(saw_lock.load(Ordering::Relaxed));
	assert_eq!(env, dx_env(&sandbox));
	assert_eq!(cached_env(&request), Some(env.clone()));
	assert_eq!(sandbox.build(&nix, &request).unwrap(), env);
	assert_eq!(nix.call_list().len(), 1);
	assert_eq!(
		sandbox.name_list(),
		["key.json", "key.lock", "key.profile", "key.profile-1-link"]
	);
}

#[test]
fn definition_that_changes_during_the_build_is_never_stored() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("old");
	let definition = sandbox.root().join("flake.nix");
	fs::write(&definition, "old").unwrap();
	let current_key = |root: &Path| fs::read_to_string(root.join("flake.nix")).ok();
	let caller = |name: &str| sandbox.caller(name);
	for code in [0_i32, 1_i32] {
		let nix = FakeNix {
			code: Some(code),
			during: Box::new(|| fs::write(&definition, "new").unwrap()),
			..sandbox.nix(&DX)
		};
		let error = build_env(&nix, &request, &caller, &current_key).unwrap_err();
		assert_eq!(
			error.message,
			"the definition of the dev shell changed while the shell was built"
		);
		fs::write(&definition, "old").unwrap();
		assert_eq!(cached_env(&request), None);
		assert_eq!(sandbox.name_list(), Vec::<String>::new());
	}
	let steady = sandbox.nix(&DX);
	drop(build_env(&steady, &request, &caller, &current_key).unwrap());
	assert!(cached_env(&request).is_some());
}

#[test]
fn second_process_waits_and_uses_the_result_of_the_first() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	fs::create_dir_all(sandbox.directory()).unwrap();
	let lock = LockFile::exclusive(&sandbox.directory().join("key.lock")).unwrap();
	let capture = ScriptedCapture::default();
	let env = thread::scope(|scope| {
		let second = scope.spawn(|| sandbox.build(&capture, &request));
		sandbox.write(&dx_env(&sandbox), &request);
		drop(lock);
		second.join().unwrap()
	});
	assert_eq!(env.unwrap(), dx_env(&sandbox));
	assert_eq!(capture.call_list(), Vec::new());
}

#[test]
fn new_key_removes_the_oldest_one() {
	let sandbox = ShellSandbox::new();
	for key in ["1", "2", "3", "4", "5", "6"] {
		let nix = sandbox.nix(&DX);
		drop(sandbox.build(&nix, &sandbox.request(key)).unwrap());
	}
	assert_eq!(cached_env(&sandbox.request("1")), None);
	assert!(cached_env(&sandbox.request("2")).is_some());
	assert_eq!(sandbox.name_list().len(), 20);
}

#[test]
fn failure_stores_nothing_but_its_message_for_the_waiters() {
	let sandbox = ShellSandbox::new();
	let error_of = |nix: &FakeNix<'_>| {
		let error = sandbox.build(nix, &sandbox.request("key")).unwrap_err();
		assert_eq!(sandbox.name_list(), ["key.lock"], "{error}");
		assert_eq!(nix.call_list().len(), 1);
		error
	};
	let evaluation = error_of(&FakeNix::failing(1_i32, "error: undefined variable 'x'"));
	assert_eq!(evaluation.message, "undefined variable 'x'");
	assert_eq!(
		evaluation.output,
		"hook noise\nerror: undefined variable 'x'"
	);
	let hook = error_of(&FakeNix {
		code: Some(7_i32),
		error: "error: harmless\ndatabase is missing",
		..sandbox.nix(&DX)
	});
	assert_eq!(
		hook.message,
		"the shell hook failed with code 7: database is missing"
	);
	assert!(!hook.output.contains("DX_DIR"));
	let silent = error_of(&FakeNix::printing(None));
	assert!(silent.message.starts_with("the shell hook ended"));
}

#[test]
fn leftover_of_a_killed_process_is_gone_before_nix_starts() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	let directory = sandbox.directory();
	fs::create_dir_all(directory.join("key.tmp/old")).unwrap();
	fs::write(directory.join("key.tmp/environment"), "OLD=1\0").unwrap();
	fs::write(directory.join("key.draft"), "").unwrap();
	sandbox.add_profile("key");
	let nix = FakeNix {
		during: Box::new(|| {
			assert!(!directory.join("key.draft").exists());
			assert!(!directory.join("key.tmp/old").exists());
			assert!(!directory.join("key.tmp/environment").exists());
			assert!(
				!sandbox
					.name_list()
					.iter()
					.any(|name| name.contains("profile"))
			);
		}),
		..FakeNix::failing(1_i32, "error: bad")
	};
	assert_eq!(sandbox.build(&nix, &request).unwrap_err().message, "bad");
}

#[test]
fn nix_that_cannot_run_is_said() {
	struct Broken;
	impl Capture for Broken {
		fn run(&self, _call: &Call) -> io::Result<Captured> {
			Err(io::Error::from(ErrorKind::OutOfMemory))
		}
	}
	let sandbox = ShellSandbox::new();
	let error = sandbox.build(&Broken, &sandbox.request("key")).unwrap_err();
	assert_eq!(error.message, "cannot run `nix`: out of memory");
	assert_eq!(sandbox.name_list(), Vec::<String>::new());
}

#[test]
fn missing_program_is_said_before_anything_starts() {
	let sandbox = ShellSandbox::new();
	let capture = ScriptedCapture::default();
	let folder = sandbox.add_root("program");
	let path = folder.clone().into_os_string();
	let caller = |name: &str| (name == "PATH").then(|| path.clone());
	let error_of = |found: &dyn Fn(&str) -> Option<OsString>| {
		build_env(&capture, &sandbox.request("key"), found, &|_| None).unwrap_err()
	};
	assert_eq!(error_of(&|_| None).message, "`nix` is not on the PATH");
	for program in ["nix", "git", "bash"] {
		let error = error_of(&caller);
		assert_eq!(error.message, format!("`{program}` is not on the PATH"));
		assert_eq!(error.output, "");
		fs::write(folder.join(program), "").unwrap();
	}
	assert_eq!(capture.call_list(), Vec::new());
}

#[test]
fn folder_without_a_flake_never_starts_nix() {
	let sandbox = ShellSandbox::new();
	fs::remove_file(sandbox.root().join("flake.nix")).unwrap();
	let capture = ScriptedCapture::default();
	let error = sandbox
		.build(&capture, &sandbox.request("key"))
		.unwrap_err();
	assert!(error.message.ends_with("/repo: no flake.nix here"));
	assert_eq!(capture.call_list(), Vec::new());
	assert!(!sandbox.directory().exists());
}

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
	let nix = sandbox.nix(&DX);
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
	let nix = sandbox.nix(&DX);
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

#[test]
fn callers_with_other_settings_store_the_same_file() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	let shell = [
		"LANG=C.UTF-8",
		"NIX_PATH=nixpkgs=/pinned",
		"PATH=/tool:/BIN",
		"XDG_CONFIG_HOME=/home/me/.config",
	];
	let same = |name: &str| match name {
		"LANG" => Some(OsString::from("C.UTF-8")),
		"NIX_PATH" => Some(OsString::from("nixpkgs=/pinned")),
		"XDG_CONFIG_HOME" => Some(OsString::from("/home/me/.config")),
		_ => sandbox.caller(name),
	};
	let other = |name: &str| match name {
		"LANG" => Some(OsString::from("fr_FR.UTF-8")),
		"NIX_PATH" => None,
		_ => sandbox.caller(name),
	};
	let stored = |caller: &dyn Fn(&str) -> Option<OsString>| {
		let nix = sandbox.nix(&shell);
		let env = sandbox.build_for(&nix, &request, caller).unwrap();
		assert_eq!(env.variable_map.len(), 3);
		let path = sandbox.directory().join("key.json");
		let text = fs::read_to_string(&path).unwrap();
		fs::remove_file(path).unwrap();
		text
	};
	assert_eq!(stored(&same), stored(&other));
}
