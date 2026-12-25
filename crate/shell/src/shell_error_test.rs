use std::path::{Path, PathBuf};

use capture::Captured;

use crate::{ShellError, ShellPlace};

fn failed(code: Option<i32>, stderr: &str, is_shell_started: bool) -> ShellError {
	let captured = Captured {
		code,
		stderr: stderr.as_bytes().to_vec(),
		stdout: b"hook says hi\n".to_vec(),
	};
	ShellError::failed(&captured, is_shell_started, Path::new("/repo"))
}

#[test]
fn message_is_the_first_error_line_of_nix() {
	let error = failed(
		Some(1_i32),
		"warning: dirty\nerror:\n  \u{2026} while calling\n     at /x\n\n  error: Needs a Newer thing\n",
		false,
	);
	assert_eq!(error.message, "needs a Newer thing");
	assert!(
		error
			.output
			.starts_with("hook says hi\nwarning: dirty\nerror:")
	);
	assert_eq!(error.to_string(), error.message);
	let build = failed(
		Some(1_i32),
		"error: Cannot build '/s/bad.drv'.\n  Reason: x\nerror: Cannot build '/s/shell.drv'.",
		false,
	);
	assert_eq!(build.message, "cannot build '/s/bad.drv'");
}

#[test]
fn ending_is_named_when_nix_gave_no_error() {
	assert_eq!(
		failed(Some(3_i32), "", false).message,
		"`nix develop` exited with code 3 before the dev shell started"
	);
	assert_eq!(
		failed(None, "", false).message,
		"`nix develop` was stopped by a signal"
	);
}

#[test]
fn failed_hook_is_named_with_its_code_and_last_line() {
	for (code, stderr, message) in [
		(
			Some(7_i32),
			"error: harmless notice\ndatabase is missing\n\n",
			"the shell hook failed with code 7: database is missing",
		),
		(Some(1_i32), "", "the shell hook failed with code 1"),
		(
			Some(0_i32),
			"error: harmless notice",
			"the shell hook ended the dev shell before its environment was read",
		),
		(None, "", "the shell hook was stopped by a signal"),
	] {
		assert_eq!(failed(code, stderr, true).message, message);
	}
}

#[test]
fn place_comes_from_nix_and_never_from_the_hook() {
	let stderr = "error: bad\n at /repo/dx/shell.nix:4:1:";
	assert_eq!(
		failed(Some(1_i32), stderr, false).place,
		Some(ShellPlace {
			column: Some(1),
			line: 4,
			path: PathBuf::from("dx/shell.nix"),
		})
	);
	assert_eq!(failed(Some(1_i32), stderr, true).place, None);
	assert_eq!(ShellError::new(stderr).place, None);
}

#[test]
fn output_is_only_the_tail() {
	let stderr = (1_i32..=100_i32)
		.map(|number| format!("line {number}"))
		.collect::<Vec<_>>()
		.join("\n");
	let output = failed(Some(1_i32), &stderr, false).output;
	assert_eq!(output.lines().count(), 40);
	assert!(output.starts_with("line 61\n"));
	assert!(output.ends_with("line 100"));
}

#[test]
fn message_is_1_line_and_keeps_an_acronym() {
	assert_eq!(ShellError::new("NIX is\nbad").message, "NIX is bad");
	assert_eq!(ShellError::new("").message, "");
	assert_eq!(ShellError::new("A").message, "a");
	assert_eq!(ShellError::at(Path::new("/x"), "gone").message, "/x: gone");
}
