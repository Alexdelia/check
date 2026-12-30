use std::path::{Path, PathBuf};

use capture::Captured;

use crate::{ShellError, ShellPlace};

const FRAME: &str = "error:
       \u{2026} while calling the 'derivationStrict' builtin
         at \u{ab}nix-internal\u{bb}/derivation-internal.nix:37:12:
           36|
           37|   strict = derivationStrict drvAttrs;
             |            ^

       (stack trace truncated; use '--show-trace' to show the full, detailed trace)

";

fn failed(trace: &str, is_shell_started: bool) -> ShellError {
	let captured = Captured {
		code: Some(1_i32),
		stderr: format!("{FRAME}{trace}").into_bytes(),
		..Captured::default()
	};
	ShellError::failed(&captured, is_shell_started, Path::new("/repo"))
}

#[test]
fn lines_after_the_message_are_kept_and_source_of_nixpkgs_is_not() {
	let error = failed(
		"       error: The option `devShell' does not exist. Definition values:
       - In `/s/flake.nix, via option perSystem':
           {
             default = <derivation nix-shell>;
           }

       Did you mean `devShells'?
",
		false,
	);
	assert_eq!(
		error.message,
		"the option `devShell' does not exist. Definition values:"
	);
	assert_eq!(
		error.detail_list(),
		[
			"- In `/s/flake.nix, via option perSystem':",
			"    {",
			"      default = <derivation nix-shell>;",
			"    }",
			"Did you mean `devShells'?",
		]
	);
	assert_eq!(error.excerpt(), [""; 0]);
}

#[test]
fn long_explanation_keeps_its_start_and_its_end() {
	let numbered = |count: u32| {
		(1..=count)
			.map(|number| format!("  line {number}"))
			.collect::<Vec<_>>()
			.join("\n")
	};
	let trace = format!(
		"error: Cannot build it.\n{lines}\nerror: next\n  other\n",
		lines = numbered(20)
	);
	assert_eq!(
		failed(&trace, false).detail_list(),
		[
			"line 1",
			"line 2",
			"line 3",
			"line 4",
			"line 5",
			".. 8 more lines",
			"line 14",
			"line 15",
			"line 16",
			"line 17",
			"line 18",
			"line 19",
			"line 20",
		]
	);
	let whole = format!("error: bad\n{lines}", lines = numbered(13));
	assert_eq!(failed(&whole, false).detail_list().len(), 13);
}

#[test]
fn excerpt_is_of_the_file_of_the_project() {
	let error = failed(
		"       \u{2026} while evaluating
         at /repo/flake.nix:12:3:
           11| {
           12|   foo
             |   ^

       error: attribute 'jqq' missing
       at /store/lib.nix:12:3:
            8|
            9| outer
             | ^
",
		false,
	);
	assert_eq!(
		error.place,
		Some(ShellPlace {
			column: Some(3),
			line: 12,
			path: PathBuf::from("flake.nix"),
		})
	);
	assert_eq!(
		error.excerpt(),
		[
			"           11| {",
			"           12|   foo",
			"             |   ^"
		]
	);
	assert_eq!(error.detail_list(), [""; 0]);
}

#[test]
fn hook_that_failed_has_no_explanation_of_nix() {
	let error = failed("error: harmless\n  more\nlast\n", true);
	assert_eq!(error.message, "the shell hook failed with code 1: last");
	assert_eq!(error.detail_list(), [""; 0]);
	assert_eq!(error.excerpt(), [""; 0]);
}
