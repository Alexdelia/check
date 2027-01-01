use std::env::consts::ARCH;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use capture::{Call, Capture, Captured};

use crate::test_support::{FakeNix, ShellSandbox, environment};
use crate::{ShellOrigin, ShellRequest};

struct FlakeOf<'test> {
	held_list: &'test [&'test str],
	seen_list: Mutex<Vec<String>>,
	shell: FakeNix<'test>,
}

impl FlakeOf<'_> {
	fn seen(&self, name: &str) {
		self.seen_list.lock().unwrap().push(name.to_owned());
	}
}

impl Capture for FlakeOf<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		let argv = call.argv();
		let name = attribute_of(argv[8]);
		self.seen(name);
		if self.held_list.contains(&name) {
			return self.shell.run(call);
		}
		fs::write(argv[2], "")?;
		fs::write(
			argv[3],
			format!("error: flake 'path:/r' does not provide attribute 'packages.x', '{name}'"),
		)?;
		Ok(Captured {
			code: Some(1_i32),
			..Captured::default()
		})
	}
}

fn command_list() -> &'static [String] {
	Box::leak(Box::new(["mise", "exec", "--"].map(str::to_owned)))
}

fn commanded() -> ShellSandbox {
	let mut sandbox = ShellSandbox::new();
	sandbox.set_origin(ShellOrigin::Command(command_list()));
	fs::remove_file(sandbox.root().join("flake.nix")).unwrap();
	sandbox
}

fn attribute_of(reference: &OsStr) -> &str {
	reference.to_str().unwrap().rsplit_once('#').unwrap().1
}

#[test]
fn old_name_of_the_dev_shell_is_asked_second_and_no_other_output_is_taken() {
	let sandbox = ShellSandbox::new();
	let new = format!("devShells.{ARCH}-linux.default");
	let old = format!("devShell.{ARCH}-linux");
	for (held, seen_list) in [
		(new.as_str(), vec![new.clone()]),
		(old.as_str(), vec![new.clone(), old.clone()]),
	] {
		let flake = FlakeOf {
			held_list: &[held],
			seen_list: Mutex::default(),
			shell: sandbox.nix(&["ONE=1", "PATH=/tool"]),
		};
		let env = sandbox.build(&flake, &sandbox.request(held)).unwrap();
		assert_eq!(env.variable_map, environment(&[("ONE", "1")]));
		assert_eq!(*flake.seen_list.lock().unwrap(), seen_list);
	}
	let without = FlakeOf {
		held_list: &[],
		seen_list: Mutex::default(),
		shell: sandbox.nix(&[]),
	};
	let error = sandbox
		.build(&without, &sandbox.request("key"))
		.unwrap_err();
	assert_eq!(error.message, "flake.nix has no dev shell");
	assert!(error.help.is_some());
}

#[test]
fn environment_of_a_command_is_asked_each_time_and_never_on_disk() {
	let sandbox = commanded();
	let tool = sandbox.nix(&[
		"OWN=TEMPORARY/own",
		"TMPDIR=TEMPORARY",
		"PATH=/tool:/BIN",
		"PLACE=ROOT/dx",
		"SECRET_TOKEN=hunter2",
	]);
	for _ in 0_i32..2_i32 {
		let env = sandbox.build(&tool, &sandbox.request("key")).unwrap();
		assert_eq!(
			env.path_list,
			[PathBuf::from("/tool"), sandbox.program_folder()]
		);
		assert_eq!(env.variable_map.len(), 3);
		assert_eq!(
			env.variable_map[OsStr::new("OWN")],
			sandbox.temporary().join("own").as_os_str()
		);
		assert_eq!(env.said, "hook noise\nwarning: Git tree is dirty");
		assert_eq!(sandbox.name_list(), [""; 0]);
	}
	let call_list = tool.call_list();
	assert_eq!(call_list.len(), 2);
	assert_eq!(call_list[0].env_list(), call_list[1].env_list());
	let work = sandbox.directory().join("command.tmp");
	assert_eq!(call_list[0].argv()[2], work.join("output"));
	assert!(call_list[0].env_list().iter().any(|entry| {
		entry.name == "TMPDIR" && entry.value.as_deref() == Some(work.join("temporary").as_os_str())
	}));
}

#[test]
fn command_that_fails_leaves_nothing() {
	let sandbox = commanded();
	let tool = FakeNix::failing(1_i32, "direnv: error .envrc is blocked");
	let error = sandbox.build(&tool, &sandbox.request("key")).unwrap_err();
	assert_eq!(error.message, "direnv: error .envrc is blocked");
	assert_eq!(sandbox.name_list(), [""; 0]);
}

#[test]
fn command_needs_neither_nix_nor_git() {
	let sandbox = commanded();
	for program in ["git", "nix"] {
		fs::remove_file(sandbox.program_folder().join(program)).unwrap();
	}
	let tool = sandbox.nix(&["ONE=1"]);
	let env = sandbox.build(&tool, &sandbox.request("key")).unwrap();
	assert_eq!(env.variable_map.len(), 1);
}

#[test]
fn second_run_does_not_wait_for_a_command_that_still_runs() {
	let sandbox = commanded();
	let quick = sandbox.nix(&["ONE=2"]);
	let slow = FakeNix {
		during: Box::new(|| {
			let env = sandbox.build(&quick, &sandbox.request("key")).unwrap();
			assert_eq!(env.variable_map, environment(&[("ONE", "2")]));
		}),
		..sandbox.nix(&["ONE=1"])
	};
	let env = sandbox.build(&slow, &sandbox.request("key")).unwrap();
	assert_eq!(env.variable_map, environment(&[("ONE", "1")]));
	assert_eq!(quick.call_list().len(), 1);
}

#[test]
fn rest_of_a_killed_run_goes_with_the_next_one() {
	let sandbox = commanded();
	for key in ["command", "command-4", "older"] {
		let folder = sandbox.directory().join(format!("{key}.tmp/89"));
		fs::create_dir_all(&folder).unwrap();
		fs::write(folder.join("output"), "said").unwrap();
		fs::write(sandbox.directory().join(format!("{key}.lock")), "").unwrap();
	}
	let tool = sandbox.nix(&["ONE=1"]);
	drop(sandbox.build(&tool, &sandbox.request("key")).unwrap());
	assert_eq!(sandbox.name_list(), [""; 0]);
}

#[test]
fn environment_is_the_same_where_the_tool_is_active_already() {
	let sandbox = commanded();
	let tool = sandbox.nix(&["MISE_ENV=ci", "PATH=/tool:/BIN"]);
	let plain = sandbox.build(&tool, &sandbox.request("key")).unwrap();
	let active = sandbox
		.build(
			&tool,
			&ShellRequest {
				given_list: &[("MISE_ENV".into(), "ci".into())],
				..sandbox.request("key")
			},
		)
		.unwrap();
	assert_eq!(plain, active);
	assert_eq!(active.variable_map, environment(&[("MISE_ENV", "ci")]));
}

#[test]
fn shell_of_a_nix_file_is_kept_from_garbage_collection_until_15_newer_ones() {
	let mut sandbox = ShellSandbox::new();
	sandbox.set_origin(ShellOrigin::NixFile(None, Path::new("shell.nix")));
	fs::create_dir_all(sandbox.directory()).unwrap();
	sandbox.add_profile("key");
	let tool = FakeNix {
		during: Box::new(|| {
			assert!(sandbox.directory().join("key.profile-7-link").is_symlink());
		}),
		..sandbox.nix(&["ONE=1"])
	};
	let asked = |key| sandbox.build(&tool, &sandbox.request(key)).unwrap();
	drop(asked("key"));
	assert_eq!(sandbox.name_list(), ["key.kept", "key.profile"]);
	assert!(!sandbox.directory().join("key.profile-7-link").is_symlink());

	let broken = FakeNix::failing(1_i32, "error: undefined variable");
	drop(sandbox.build(&broken, &sandbox.request("key")).unwrap_err());
	assert!(sandbox.name_list().contains(&"key.kept".to_owned()));
}

#[test]
fn variable_the_command_sets_is_kept_when_the_caller_has_it_already() {
	let sandbox = commanded();
	let variable_list = [
		("HTTPS_PROXY", "http://p:3128"),
		("NIX_CONFIG", "cores = 1"),
		("SSL_CERT_FILE", "/etc/team.crt"),
		("XDG_DATA_HOME", "/home/me/data"),
	];
	let printed = variable_list.map(|(name, value)| format!("{name}={value}"));
	let tool = sandbox.nix(&printed.each_ref().map(String::as_str));
	let plain = sandbox.build(&tool, &sandbox.request("key")).unwrap();
	let active = sandbox
		.build_for(&tool, &sandbox.request("key"), &|name| {
			let own = variable_list.iter().find(|(known, _)| *known == name);
			own.map_or_else(|| sandbox.caller(name), |(_, value)| Some(value.into()))
		})
		.unwrap();
	assert_eq!(plain, active);
	assert_eq!(active.variable_map, environment(&variable_list));
}

#[test]
fn run_beside_another_one_gets_the_same_environment() {
	let sandbox = commanded();
	let told = ["CALLED=-- WORK/environment", "OWN=TEMPORARY/own"];
	let asked = |tool: &FakeNix<'_>| sandbox.build(tool, &sandbox.request("key")).unwrap();
	let beside = Mutex::new(None);
	let first = FakeNix {
		during: Box::new(|| *beside.lock().unwrap() = Some(asked(&sandbox.nix(&told)))),
		..sandbox.nix(&told)
	};
	let env = asked(&first);
	assert_eq!(*beside.lock().unwrap(), Some(env));
}

#[test]
fn second_run_does_not_wait_for_a_nix_file_that_is_still_asked() {
	let mut sandbox = ShellSandbox::new();
	sandbox.set_origin(ShellOrigin::NixFile(None, Path::new("shell.nix")));
	let asked = |tool: &FakeNix<'_>| sandbox.build(tool, &sandbox.request("key")).unwrap();
	let quick = sandbox.nix(&["ONE=1"]);
	let slow = FakeNix {
		during: Box::new(|| {
			assert_eq!(asked(&quick).variable_map, environment(&[("ONE", "1")]));
		}),
		..sandbox.nix(&["ONE=1"])
	};
	assert_eq!(asked(&slow).variable_map, environment(&[("ONE", "1")]));
	assert_eq!(quick.call_list().len(), 1);
	let profile_list = ["key-1.profile", "key.profile"];
	assert_eq!(held(&sandbox, ".profile"), profile_list);
	assert_eq!(held(&sandbox, ".tmp"), [""; 0]);
	drop(asked(&slow));
	assert_eq!(held(&sandbox, ".profile"), ["key.profile"]);
	assert_eq!(held(&sandbox, ".kept"), ["key.kept"]);
}

fn held(sandbox: &ShellSandbox, ending: &str) -> Vec<String> {
	sandbox
		.name_list()
		.into_iter()
		.filter(|name| name.ends_with(ending))
		.collect()
}
