use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, view};

#[test]
fn unused_dependency_is_placed_in_its_manifest() {
	let stdout = b"Analyzing dependencies of crates in this directory...\ncargo-machete found the following unused dependencies in this directory:\na -- ./Cargo.toml:\n\tserde\n\ttokio\nb -- ./crate/b/Cargo.toml:\n\tserde\n\nIf you believe cargo-machete is wrong\n\nFor example:\n\n[package.metadata.cargo-machete]\nignored = [\"prost\"]\nDone!\n";
	let parsed = parse_stdout(&Parser::CargoMachete, stdout);
	assert_eq!(
		view(&parsed),
		[
			"error ./Cargo.toml unused dependency `serde` [-]",
			"error ./Cargo.toml unused dependency `tokio` [-]",
			"error ./crate/b/Cargo.toml unused dependency `serde` [-]",
		]
	);
	assert!(parsed.text.ends_with("ignored = [\"prost\"]\nDone!"));
}

#[test]
fn clean_run_has_no_finding() {
	let stdout =
		b"cargo-machete did not find any unused dependencies in this directory. Good job!\nDone!\n";
	let parsed = parse_stdout(&Parser::CargoMachete, stdout);
	assert_eq!(view(&parsed), [""; 0]);
	assert!(parsed.text.ends_with("Done!"));
}

#[test]
fn unreadable_manifest_is_a_finding() {
	let stderr = b"error when handling ./Cargo.toml: TOML parse error at line 6, column 7\n  |\n6 | zz = [\n  |       ^\nunclosed array, expected `]`\n: TOML parse error at line 6, column 7\n";
	assert_eq!(
		view(&parse_both(&Parser::CargoMachete, b"Done!\n", stderr)),
		["error ./Cargo.toml:6:7 TOML parse error: unclosed array, expected `]` [-]"]
	);
}

#[test]
fn missing_manifest_is_a_finding() {
	let stderr = b"error when handling ./Cargo.toml: no such file";
	assert_eq!(
		view(&parse_both(&Parser::CargoMachete, b"", stderr)),
		["error ./Cargo.toml no such file [-]"]
	);
}

#[test]
fn missing_directory_is_a_refusal() {
	let stderr = b"Error: Errors when walking over directories:\n/nope: IO error\n";
	let parsed = parse_both(&Parser::CargoMachete, b"Done!\n", stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert!(parsed.text.ends_with("/nope: IO error"));
	assert_eq!(
		parsed.refusal.as_deref(),
		Some("Errors when walking over directories: /nope: IO error")
	);
}
