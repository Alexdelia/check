use std::env::consts::ARCH;
use std::fs;

use tempfile::TempDir;

use crate::flake_attribute::{absent_shell_error, flake_attribute, is_not_in_flake};

#[test]
fn only_the_name_that_was_asked_is_not_there() {
	let wanted = flake_attribute(None, false);
	let told = |name: &str| {
		format!(
			"error: flake 'path:/r' does not provide attribute 'packages.{ARCH}-linux.x', '{name}'"
		)
	};

	assert!(is_not_in_flake(&told(&wanted), &wanted));
	assert!(!is_not_in_flake(&told("lib.other"), &wanted));
	assert!(!is_not_in_flake(
		&format!("error: attribute '{wanted}' missing"),
		&wanted
	));
	assert_eq!(
		flake_attribute(None, true),
		format!("devShell.{ARCH}-linux")
	);
}

#[test]
fn flake_without_a_dev_shell_is_told_with_its_repair() {
	let folder = TempDir::new().unwrap();
	let error = absent_shell_error(None, folder.path());
	assert_eq!(error.message, "flake.nix has no dev shell");
	assert_eq!(
		*error.help.unwrap(),
		*format!(
			"write devShells.{ARCH}-linux.default in flake.nix, or take [shell] out of check.toml"
		)
	);

	fs::write(folder.path().join("shell.nix"), "").unwrap();
	let known = absent_shell_error(None, folder.path());
	assert_eq!(
		known.help.as_deref(),
		Some("[shell] nix = \"shell.nix\" in check.toml")
	);
	assert_eq!(
		absent_shell_error(Some("ci"), folder.path()).message,
		"flake.nix has no dev shell 'ci'"
	);
}
