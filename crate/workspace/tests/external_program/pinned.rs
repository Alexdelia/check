use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use workspace::{OpenErrorKind, Opening};

use crate::sandbox::{PLAIN, SHELL, Sandbox, staged, worktree};

fn program(sandbox: &Sandbox, name: &str) -> PathBuf {
	let path = sandbox.path(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	let _: u64 = fs::copy(sandbox.path("running/environment-program"), &path).unwrap();
	fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();
	path
}

fn pinning() -> Sandbox {
	let sandbox = Sandbox::with_shell("");
	sandbox.nix(&format!(
		"export PATH='{folder}':\"$PATH\"",
		folder = sandbox.path("pinned/bin").display()
	));
	sandbox
}

fn pinned_program(sandbox: &Sandbox) -> Option<PathBuf> {
	match sandbox.open(&worktree()).unwrap() {
		Opening::Pinned(pinned) => Some(pinned.program),
		Opening::Ready(_) => None,
	}
}

#[test]
fn program_of_the_shell_is_returned_before_the_setting_is_judged() {
	let mut sandbox = pinning();
	let pinned = program(&sandbox, "pinned/bin/check");
	sandbox.running = Some(program(&sandbox, "home/bin/check"));
	sandbox.write(
		"check.toml",
		&format!("{SHELL}key_of_a_newer_version = 1\n"),
	);

	assert_eq!(pinned_program(&sandbox), Some(pinned.clone()));
	assert_eq!(sandbox.capture.count("merge-base"), 0);

	sandbox.running = Some(pinned);
	assert_eq!(sandbox.error(&worktree()).kind, OpenErrorKind::Setting);
}

#[test]
fn running_program_behind_its_wrapper_or_already_started_is_not_pinned_again() {
	let mut sandbox = pinning();
	drop(program(&sandbox, "pinned/bin/check"));
	sandbox.running = Some(program(&sandbox, "pinned/bin/.check-wrapped"));
	assert_eq!(pinned_program(&sandbox), None);

	sandbox.running = Some(program(&sandbox, "home/bin/check"));
	assert!(pinned_program(&sandbox).is_some());
	sandbox.set("CHECK_PINNED", "1");
	assert_eq!(pinned_program(&sandbox), None);
	sandbox.set("CHECK_PINNED", "");
	sandbox.running = None;
	assert_eq!(pinned_program(&sandbox), None);
}

#[test]
fn shell_of_an_extended_file_pins_too() {
	let mut sandbox = pinning();
	drop(program(&sandbox, "pinned/bin/check"));
	sandbox.running = Some(program(&sandbox, "home/bin/check"));
	sandbox.write("dx/base.toml", SHELL);
	sandbox.write("check.toml", "extend = [\"dx/base.toml\"]\n");

	assert!(pinned_program(&sandbox).is_some());
}

#[test]
fn staged_shell_decides_which_program_is_pinned() {
	let mut sandbox = pinning();
	drop(program(&sandbox, "pinned/bin/check"));
	sandbox.running = Some(program(&sandbox, "home/bin/check"));
	sandbox.write("check.toml", PLAIN);

	assert!(matches!(
		sandbox.open(&staged()).unwrap(),
		Opening::Pinned(_)
	));
	assert_eq!(pinned_program(&sandbox), None);
}
