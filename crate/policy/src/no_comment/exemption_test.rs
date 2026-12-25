use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, report};

const SECOND: &str = "second comment after a TODO";

#[test]
fn marker_comment_is_accepted_in_every_language() {
	for (path, content) in [
		("a.ts", "const x = 1; // TODO: see https://x.y/z\n"),
		("a.ts", "/* FIXME: later */ const y = 1;\n"),
		("a.ts", "// TODO: rename a/*.ts\n"),
		("a.rs", "let x = 1; // TODO: later\n"),
		("a.rs", "/* FIXME: later */\n"),
		("a.rs", "/// TODO: later\n"),
		("a.rs", "//! FIXME: later\n"),
		("a.rs", "/* TODO: x\n * y */\n"),
		("a.nix", "/* TODO: x */ a = \"#fff\";\n"),
		("a.nix", "a = 1; # TODO: x\n"),
		("a.sh", "echo # TODO: see #12\n"),
		("a.toml", "a = 1 # FIXME: x\n"),
		("a.yaml", "a: 1 # TODO: see link above\n"),
	] {
		assert_accepted(&NoComment, path, &[content]);
	}
}

#[test]
fn marker_must_open_the_comment() {
	for (path, content, column) in [
		("a.rs", "// explain why, TODO: x\n", "1"),
		("a.rs", "/** TODO: x */\n", "1"),
		("a.rs", "/*\nTODO: x */\n", "1"),
		("a.rs", "// TODO x\n", "1"),
		("a.ts", "/// TODO: x\n", "1"),
		("a.sh", "a ## TODO: x\n", "3"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			[format!("1:{column}: comment")],
			"{path} {content}"
		);
	}
}

#[test]
fn second_comment_riding_on_a_marker_is_refused_where_it_starts() {
	for (path, content, column) in [
		("a.ts", "// TODO: z // @ts-expect-error\n", "12"),
		("a.ts", "const x = 1; // TODO: x // y\n", "25"),
		("a.rs", "// TODO: x // y\n", "12"),
		("a.rs", "/* TODO: x // y */\n", "12"),
		("a.nix", "a = 1; # TODO: x # y\n", "18"),
		("a.nix", "a = 1; # TODO: x /* y\n", "18"),
		("a.bash", "echo hi # TODO: x # y\n", "19"),
		("a.toml", "a = 1 # FIXME: x # y\n", "18"),
		("a.yaml", "a: 1 # TODO: see https://x.y/z#frag\n", "31"),
		(
			"a.nix",
			"a = 1; # TODO: https://x.y/z#deadnix: skip\n",
			"29",
		),
		("a.py", "x = 1  # TODO: x#noqa: E501\n", "17"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			[format!("1:{column}: {SECOND}")],
			"{path} {content}"
		);
	}
}

#[test]
fn only_the_first_comment_of_a_line_may_be_a_marker() {
	for (path, content, column) in [
		(
			"a.ts",
			"/* TODO: x */ // deno-coverage-ignore-start\n",
			"15",
		),
		("a.ts", "/* TODO: z */ // @ts-expect-error\n", "15"),
		("a.ts", "const x = 1; /* TODO: x */ /* y */\n", "28"),
		("a.ts", "/* TODO: x *///deno-coverage-ignore\n", "14"),
		("a.ts", "/* TODO: x */const y = 1;/* z */\n", "26"),
		("a.rs", "/* TODO: x */ /* y */\n", "15"),
		("a.rs", "/* TODO: x */ // TODO: y\n", "15"),
		("a.nix", "a = 1; /* TODO: x */#deadnix: skip\n", "21"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			[format!("1:{column}: comment")],
			"{path} {content}"
		);
	}
}

#[test]
fn comment_before_a_marker_is_refused() {
	for (path, content) in [
		("a.ts", "// deno-coverage-ignore-start // TODO: x\n"),
		(
			"a.ts",
			"// biome-ignore lint/suspicious/noExplicitAny: y // TODO: z\n",
		),
		("a.ts", "// @ts-expect-error // TODO: z\n"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			["1:1: comment"],
			"{path} {content}"
		);
	}
}

#[test]
fn bare_link_alone_on_its_line_is_accepted() {
	for (path, content) in [
		("a.rs", "/// <https://example.com>\n"),
		("a.rs", "/// <https://x.y/z>\n"),
		("a.rs", "//! https://x.y/z\n"),
		("a.rs", "\t// http://x.y/z\r\n"),
		(
			"a.yaml",
			"# https://x.y/z#frag\na: 1 # TODO: see link above\n",
		),
		("a.yaml", "# https://x.y/z\na: 1\n"),
		("a.py", "# https://x.y/z#frag\nx = 1\n"),
		("a.py", "# https://x.y/z\nx = 1\n"),
		("a.sh", "echo\n#https://x.y/z\n"),
	] {
		assert_accepted(&NoComment, path, &[content]);
	}
}

#[test]
fn link_with_anything_else_is_refused() {
	for (path, content, column) in [
		("a.rs", "// see https://x.y/z\n", "1"),
		("a.rs", "// https://x.y/z note\n", "1"),
		("a.rs", "// https://x.y/z\u{a0}note\n", "1"),
		("a.rs", "// https://\n", "1"),
		("a.rs", "// ftp://x.y/z\n", "1"),
		("a.rs", "/* https://x.y/z */\n", "1"),
		("a.rs", "//// https://x.y/z\n", "1"),
		("a.rs", "let x = 1; // https://x.y/z\n", "12"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			[format!("1:{column}: comment")],
			"{path} {content}"
		);
	}
}

#[test]
fn shebang_needs_an_absolute_path_on_the_first_line() {
	assert_accepted(&NoComment, "a.sh", &["#!/bin/sh\necho\n"]);
	assert_eq!(report(&NoComment, "a.sh", "#! sh\n"), ["1:1: comment"]);
	assert_eq!(
		report(&NoComment, "a.sh", "\n#!/bin/sh\n"),
		["2:1: comment"]
	);
}
