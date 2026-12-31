use std::env::consts::ARCH;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

use capture::{Call, Capture, Captured};

use crate::ShellOrigin;
use crate::test_support::{FakeNix, ShellSandbox, environment};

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
		"OWN=WORK/own",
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
		assert_eq!(sandbox.name_list(), ["key.lock"]);
		assert_eq!(fs::read(sandbox.directory().join("key.lock")).unwrap(), b"");
	}
	assert_eq!(tool.call_list().len(), 2);
}

#[test]
fn command_that_fails_leaves_nothing() {
	let sandbox = commanded();
	let tool = FakeNix::failing(1_i32, "direnv: error .envrc is blocked");
	let error = sandbox.build(&tool, &sandbox.request("key")).unwrap_err();
	assert_eq!(error.message, "direnv: error .envrc is blocked");
	assert_eq!(sandbox.name_list(), ["key.lock"]);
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
