use crate::Parser;
use crate::test_support::{parse_both, parse_stderr, view};

const NOTHING: [&str; 0] = [];

#[test]
fn failed_example_is_read_with_its_cause_and_without_the_summaries() {
	let stdout = b"running 5 tests\ntest src/lib.rs - two (line 5) ... FAILED\ntest my - dir/src/lib.rs - One::one (line 1) - compile ... FAILED\ntest src/lib.rs - three (line 9) ... ok\ntest src/lib.rs - five (line 15) ... ignored\n\n---- src/lib.rs - two (line 5) stdout ----\nerror[E0425]: cannot find value `missing` in this scope\n --> src/lib.rs:6:1\n  |\n6 | missing\n  | ^^^^^^^\n\nerror: aborting due to 1 previous error\ntest result: FAILED. 2 passed; 2 failed; 1 ignored\n";
	let stderr =
		b"error: doctest failed, to rerun pass `--doc`\nerror: 1 target failed:\n    `--doc`\n";
	let parsed = parse_both(&Parser::Doctest, stdout, stderr);
	assert_eq!(
		view(&parsed),
		[
			"error src/lib.rs:5 two (line 5) ... FAILED [-]",
			"error my - dir/src/lib.rs:1 One::one (line 1) - compile ... FAILED [-]",
			"error src/lib.rs:6:1 cannot find value `missing` in this scope [E0425]",
		]
	);
	assert_eq!(parsed.refusal, None);
	assert!(parsed.text.starts_with("running 5 tests"));
	assert!(parsed.text.ends_with("`--doc`"));
}

#[test]
fn without_a_failed_example_cargo_is_read() {
	let stderr = b"error: no library targets found in package `app`\nerror: could not compile `app` (lib) due to 1 previous error\n";
	assert_eq!(
		view(&parse_stderr(&Parser::Doctest, stderr)),
		["error  no library targets found in package `app` [-]"]
	);
}

#[test]
fn killed_example_is_still_a_failure() {
	let stdout = b"\nrunning 3 tests\n";
	let stderr = b"error: doctest failed, to rerun pass `--doc`\n\nCaused by:\n  process didn't exit successfully: `rustdoc --test src/lib.rs` (signal: 11, SIGSEGV: invalid memory reference)\n";
	let found = view(&parse_both(&Parser::Doctest, stdout, stderr));
	assert_eq!(found.len(), 1);
	assert!(found[0].contains("SIGSEGV"), "{found:?}");
}

#[test]
fn passed_run_is_clean() {
	let stdout =
		b"\nrunning 1 test\ntest src/lib.rs - one (line 1) ... ok\n\ntest result: ok. 1 passed\n";
	let stderr = b"    Finished `test` profile target(s) in 0.10s\n   Doc-tests app\n";
	let parsed = parse_both(&Parser::Doctest, stdout, stderr);
	assert_eq!(view(&parsed), NOTHING);
	assert_eq!(parsed.refusal, None);
}
