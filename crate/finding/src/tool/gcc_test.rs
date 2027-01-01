use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Parser;
use crate::test_support::{parse_stderr, parse_stdout, view};

fn assert_line(line: &str, expected: &str) {
	let parsed = parse_stdout(&Parser::Gcc, line.as_bytes());
	assert_eq!(view(&parsed), [expected], "{line}");
	assert_eq!(parsed.text, line);
}

#[test]
fn every_optional_part_may_be_missing() {
	for (line, expected) in [
		(
			"a.c:3:5: error: bad thing [x-1]",
			"error a.c:3:5 bad thing [x-1]",
		),
		(
			"/repo/a.c:3:5: warning: bad",
			"warning /repo/a.c:3:5 bad [-]",
		),
		("a.c:3: bad thing", "error a.c:3 bad thing [-]"),
		("a.c:3:5: bad thing [x]", "error a.c:3:5 bad thing [x]"),
		(
			"a.c:3:5: fatal error: a.h: No such file",
			"error a.c:3:5 a.h: No such file [-]",
		),
		(
			"a.c:3:5: warning: unused [-Wunused-variable]",
			"warning a.c:3:5 unused [-Wunused-variable]",
		),
		(
			"a.sh:2:6: note: Double quote [SC2086]",
			"info a.sh:2:6 Double quote [SC2086]",
		),
		(
			"a.rs:2:5: error[E0308]: mismatched types",
			"error a.rs:2:5 mismatched types [E0308]",
		),
		("my dir/a.c:3:5: bad", "error my dir/a.c:3:5 bad [-]"),
		(
			"my file.txt:3: trailing whitespace.",
			"error my file.txt:3 trailing whitespace [-]",
		),
		(
			"my dir/Makefile:4: undefined name",
			"error my dir/Makefile:4 undefined name [-]",
		),
		(
			"a.yaml:3:5: [strange] thing",
			"error a.yaml:3:5 [strange] thing [-]",
		),
		(
			"a.c:3:5: expected foo: bar",
			"error a.c:3:5 expected foo: bar [-]",
		),
	] {
		assert_line(line, expected);
	}
}

#[test]
fn dialect_of_known_tools_is_read() {
	for (line, expected) in [
		(
			"bad.yaml:2:5: [error] too many spaces (colons)",
			"error bad.yaml:2:5 too many spaces [colons]",
		),
		(
			"bad.yaml:1:1: [warning] missing (see docs)",
			"warning bad.yaml:1:1 missing (see docs) [-]",
		),
		(
			"hadolint:Dockerfile:1: DL3006 warning: Always tag",
			"warning Dockerfile:1 Always tag [DL3006]",
		),
		(
			"Dockerfile:2 SC2164 info: Use cd",
			"info Dockerfile:2 Use cd [SC2164]",
		),
		(
			"a.py:1:8: F401 [*] `os` imported but unused",
			"error a.py:1:8 `os` imported but unused [F401]",
		),
	] {
		assert_line(line, expected);
	}
}

#[test]
fn line_that_is_not_a_diagnostic_is_ignored() {
	let stdout = b"12:30:45: starting\n2026-12-23 19:47:24: [error] log\n2026-12-23T19:47:24: x\nsee http://localhost:8080: refused\nhttp://localhost:80: refused\n  a.c:3:5: indented\nIn file included from a.h:3:\nat line a b:12: x\nmake: *** [build/a.mk:3: all] Error 1\nread from /repo/a.c:3: done\na.c:3 words\nCannot find x\n1 file failed\n";
	let parsed = parse_stdout(&Parser::Gcc, stdout);
	assert_eq!(view(&parsed), [""; 0]);
	assert!(parsed.text.ends_with("1 file failed"));
}

#[test]
fn note_explains_the_finding_before_it() {
	let stdout = b"a.c:3:5: error: redefinition of x\na.c:1:5: note: previous definition is here\nb.c:1: warning: odd\n";
	assert_eq!(
		view(&parse_stdout(&Parser::Gcc, stdout)),
		[
			"error a.c:3:5 redefinition of x [-]\na.c:1:5: previous definition is here",
			"warning b.c:1 odd [-]",
		]
	);
	assert_eq!(
		view(&parse_stdout(&Parser::Gcc, b"a.c:1:5: note: alone\n")),
		["info a.c:1:5 alone [-]"]
	);
}

#[test]
fn header_with_a_place_below_is_read() {
	let stderr = b"\x1b[1;31m  Error\x1b[0m: \x1b[1mexpected value\x1b[0m\n    \x1b[90mat\x1b[0m \x1b[36mb.toml:2:5\x1b[0m\n  Error: \"b.toml\" failed to parse\n1 file failed to be linted\n";
	let parsed = parse_stderr(&Parser::Gcc, stderr);
	assert_eq!(view(&parsed), ["error b.toml:2:5 expected value [-]"]);
	assert!(
		parsed
			.text
			.starts_with("  Error: expected value\n    at b.toml:2:5\n")
	);
}

#[test]
fn path_that_is_not_utf8_is_kept() {
	let parsed = parse_stdout(&Parser::Gcc, b"caf\xe9.c:3:5: bad \xff\n");
	assert_eq!(
		parsed.finding_list[0].path.as_deref(),
		Some(Path::new(OsStr::from_bytes(b"caf\xe9.c")))
	);
	assert_eq!(parsed.finding_list[0].message, "bad \u{fffd}");
	assert_eq!(parsed.text, "caf\u{fffd}.c:3:5: bad \u{fffd}");
}

#[test]
fn name_of_the_tool_before_the_path_and_no_column_is_read() {
	let parsed = parse_stdout(
		&Parser::Gcc,
		concat!(
			"hadolint:Dockerfile:1: DL3006 warning: tag the version\n",
			"docs/a.md:3: two spaces\n",
			"a.c:3:4: error: bad\n",
		)
		.as_bytes(),
	);
	assert_eq!(
		view(&parsed),
		[
			"warning Dockerfile:1 tag the version [DL3006]",
			"error docs/a.md:3 two spaces [-]",
			"error a.c:3:4 bad [-]",
		]
	);
}
