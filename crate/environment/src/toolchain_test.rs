use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use capture::test_support::ScriptedCapture;
use jiff::{SignedDuration, Timestamp};

use crate::test_support::{Sandbox, preset_command};

const RUSTUP: &str = "home/.cargo/bin/rustup";

fn compiler(sandbox: &Sandbox) -> PathBuf {
	sandbox.path("home/.cargo/bin/rustc")
}

fn answering(sandbox: &Sandbox, text: &str) -> ScriptedCapture {
	ScriptedCapture::default().stdout(&[compiler(sandbox).to_str().unwrap(), "-vV"], text)
}

fn part(sandbox: &Sandbox, program: &str) -> String {
	sandbox.part(&preset_command(&[program]), &format!("program {program}"))
}

fn with_proxy() -> Sandbox {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program(RUSTUP, "rustup"));
	drop(sandbox.link("home/.cargo/bin/rustc", "rustup"));
	drop(sandbox.link("home/.cargo/bin/cargo", "rustup"));
	fs::hard_link(
		sandbox.path(RUSTUP),
		sandbox.path("home/.cargo/bin/rustfmt"),
	)
	.unwrap();
	sandbox.search_in(&["home/.cargo/bin"]);
	sandbox.capture = answering(&sandbox, "rustc 1.90.0");
	sandbox
}

#[test]
fn proxy_is_the_toolchain_it_starts_asked_once_per_run() {
	let mut sandbox = with_proxy();
	let one = part(&sandbox, "cargo");
	assert_eq!(part(&sandbox, "rustfmt"), one);
	assert_eq!(part(&sandbox, "rustc"), one);
	assert_eq!(sandbox.capture.call_list().len(), 1);
	sandbox.capture = answering(&sandbox, "rustc 1.91.0");
	assert_eq!(part(&sandbox, "cargo"), one);
	sandbox.now -= SignedDuration::from_secs(1);
	assert_ne!(part(&sandbox, "cargo"), one);
}

#[test]
fn rustup_and_the_other_tools_beside_it_are_files() {
	let sandbox = with_proxy();
	drop(sandbox.program("home/.cargo/bin/cargo-nextest", "nextest"));
	assert_ne!(part(&sandbox, "rustup"), part(&sandbox, "cargo-nextest"));
	assert_eq!(sandbox.capture.call_list().len(), 0);
}

#[test]
fn proxy_linked_from_another_folder_finds_its_compiler() {
	let mut sandbox = with_proxy();
	drop(sandbox.link("bin/cargo", "../home/.cargo/bin/cargo"));
	sandbox.search_in(&["bin"]);
	assert!(!part(&sandbox, "cargo").starts_with("unknown"));
}

#[test]
fn compiler_is_asked_with_the_variables_of_the_check() {
	let mut sandbox = with_proxy();
	fs::create_dir_all(sandbox.path("work/one/dx")).unwrap();
	sandbox.set("RUSTUP_TOOLCHAIN", "nightly");
	sandbox.set("API_TOKEN", "hunter2");
	let mut check = preset_command(&["cargo"]);
	check.directory = PathBuf::from("dx");
	drop(sandbox.environment(&check));
	let call_list = sandbox.capture.call_list();
	let [call] = call_list.as_slice() else {
		panic!("{call_list:?}");
	};
	assert!(!call.inherits_env());
	assert_eq!(call.directory(), sandbox.path("work/one/dx"));
	let name_list: Vec<&OsStr> = call
		.env_list()
		.iter()
		.map(|variable| variable.name.as_os_str())
		.collect();
	assert_eq!(
		name_list,
		[
			"CARGO_HOME",
			"RUSTUP_HOME",
			"RUSTUP_TOOLCHAIN",
			"RUSTUP_AUTO_INSTALL"
		]
	);
}

#[test]
fn toolchain_that_does_not_answer_is_never_the_same_twice() {
	let mut sandbox = with_proxy();
	let compiler = compiler(&sandbox);
	let argv = [compiler.to_str().unwrap(), "-vV"];
	for capture in [
		ScriptedCapture::default().failure(&argv, ErrorKind::NotFound),
		ScriptedCapture::default().code(&argv, 1, "toolchain is not installed"),
		ScriptedCapture::default().stdout(&argv, ""),
	] {
		sandbox.capture = capture;
		sandbox.now = Timestamp::from_second(sandbox.now.as_second().saturating_add(1)).unwrap();
		let one = part(&sandbox, "cargo");
		sandbox.now = Timestamp::from_second(sandbox.now.as_second().saturating_add(1)).unwrap();
		assert_ne!(part(&sandbox, "cargo"), one);
	}
}

#[test]
fn absent_toolchain_is_told_from_one_that_does_not_answer() {
	let mut sandbox = with_proxy();
	let compiler = compiler(&sandbox);
	let argv = [compiler.to_str().unwrap(), "-vV"];
	let check = preset_command(&["cargo"]);
	assert!(sandbox.environment(&check).toolchain().is_some());
	sandbox.capture = ScriptedCapture::default().code(
		&argv,
		1,
		"error: toolchain '1.85.0-x86_64-unknown-linux-gnu' is not installed\nhelp: run `rustup toolchain install` to install it\n",
	);
	sandbox.now = Timestamp::from_second(sandbox.now.as_second().saturating_add(1)).unwrap();
	let absent = sandbox.environment(&check);
	assert_eq!(
		absent.absent_toolchain(),
		Some("1.85.0-x86_64-unknown-linux-gnu")
	);
	assert_eq!(absent.toolchain(), None);
	sandbox.capture = ScriptedCapture::default().code(&argv, 1, "error: no such thing");
	sandbox.now = Timestamp::from_second(sandbox.now.as_second().saturating_add(1)).unwrap();
	let unknown = sandbox.environment(&check);
	assert_eq!(unknown.absent_toolchain(), None);
	assert_eq!(unknown.toolchain(), None);
}
