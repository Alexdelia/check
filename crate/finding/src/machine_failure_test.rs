use crate::Finding;

#[test]
fn message_of_a_missing_piece_of_the_machine_judges_no_source() {
	for message in [
		"failed to run custom build command for `a v0.1.0 (/repo)`",
		"cannot update the lock file /repo/Cargo.lock because --locked was passed to prevent this",
		"can't find crate for `std`",
		"found crate `a` compiled by an incompatible version of rustc",
		"linking with `cc` failed: exit status: 1",
		"linker `clang` not found",
		"fatal error: zlib.h: No such file or directory",
		"'zlib.h' file not found",
		"No space left on device (os error 28)",
		"Cannot find module 'react' or its corresponding type declarations.",
		"Cannot find implementation or library stub for module named \"yaml\"",
		"Library stubs not installed for \"yaml\"",
		"Import \"yaml\" could not be resolved",
		"Unable to resolve path to module 'react'",
		"Target of URI doesn't exist: 'package:a/a.dart'",
		"no required module provides package example.com/a",
		"line 3: jq: command not found",
	] {
		assert!(Finding::error(message).is_machine_failure(), "{message}");
		assert!(!Finding::warning(message).is_machine_failure(), "{message}");
	}
}

#[test]
fn message_about_a_source_is_no_failure_of_the_machine() {
	for message in [
		"mismatched types: expected `u8`, found `u16`",
		"can't find crate for `serde`",
		"cannot find value `standard` in this scope",
		"unused variable: `linker`",
		"file is too long",
	] {
		assert!(!Finding::error(message).is_machine_failure(), "{message}");
	}
	let told = Finding {
		is_machine: true,
		..Finding::error("it broke")
	};
	assert!(told.is_machine_failure());
}
