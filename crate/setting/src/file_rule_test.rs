use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;

use crate::FileRule;
use crate::glob_cache::GlobCache;
use crate::path_choice::PathChoice;

fn owned(list: &[&str]) -> Vec<String> {
	list.iter().map(|&text| text.to_owned()).collect()
}

fn rule(include: &[&str], exclude: &[&str]) -> FileRule {
	FileRule::new(&owned(include), &owned(exclude)).unwrap()
}

fn selected<'path>(
	include: &[&str],
	exclude: &[&str],
	path_list: &[&'path str],
) -> Vec<&'path str> {
	let rule = rule(include, exclude);
	path_list
		.iter()
		.copied()
		.filter(|path| rule.selects(Path::new(path)))
		.collect()
}

#[test]
fn pattern_without_separator_matches_the_name_at_any_depth() {
	let path_list = ["a.md", "x/y/b.md", "x.md.rs", "md"];
	assert_eq!(selected(&["*.md"], &[], &path_list), ["a.md", "x/y/b.md"]);
	assert_eq!(
		selected(&["*.{md,rs}"], &[], &path_list),
		["a.md", "x/y/b.md", "x.md.rs"]
	);
}

#[test]
fn pattern_with_separator_is_anchored() {
	let path_list = ["README.md", "a/README.md", "dx/a", "dx/b/c", "a/dx/d"];
	assert_eq!(selected(&["/README.md"], &[], &path_list), ["README.md"]);
	assert_eq!(selected(&["./README.md"], &[], &path_list), ["README.md"]);
	assert_eq!(selected(&["dx/**"], &[], &path_list), ["dx/a", "dx/b/c"]);
	assert_eq!(selected(&["/dx/*"], &[], &path_list), ["dx/a"]);
	assert_eq!(selected(&["/*"], &[], &path_list), ["README.md"]);
}

#[test]
fn star_question_mark_and_class_stop_at_a_separator() {
	let path_list = ["a/b", "a-b", "axb", "a/x/b"];
	assert_eq!(selected(&["/a?b"], &[], &path_list), ["a-b", "axb"]);
	assert_eq!(selected(&["/a*b"], &[], &path_list), ["a-b", "axb"]);
	assert_eq!(selected(&["/a[!-]b"], &[], &path_list), ["axb"]);
	assert_eq!(selected(&["/a[a-z]b"], &[], &path_list), ["axb"]);
	assert_eq!(selected(&["a/**/b"], &[], &path_list), ["a/b", "a/x/b"]);
}

#[test]
fn directory_name_covers_what_it_holds() {
	let path_list = ["vendor/a/b", "x/vendor/c", "vendor", "vendored/d", "x/y/e"];
	assert_eq!(
		selected(&["vendor"], &[], &path_list),
		["vendor/a/b", "x/vendor/c", "vendor"]
	);
	assert_eq!(
		selected(&["vendor/"], &[], &path_list),
		["vendor/a/b", "x/vendor/c"]
	);
	assert_eq!(selected(&["/vendor/"], &[], &path_list), ["vendor/a/b"]);
	assert_eq!(selected(&["x/y"], &[], &path_list), ["x/y/e"]);
	assert_eq!(
		selected(&["{vendor,vendored}"], &[], &path_list),
		["vendor/a/b", "x/vendor/c", "vendor", "vendored/d"]
	);
	assert_eq!(selected(&["*/y/"], &[], &path_list), ["x/y/e"]);
}

#[test]
fn empty_alternative_is_kept() {
	assert_eq!(
		selected(&["a{,.bak}"], &[], &["a", "a.bak", "a.b"]),
		["a", "a.bak"]
	);
}

#[test]
fn exclude_and_negation_take_away() {
	let path_list = ["a.md", "b.md", "c/d.md"];
	assert_eq!(selected(&["*.md"], &["c"], &path_list), ["a.md", "b.md"]);
	assert_eq!(
		selected(&["*.md", "!a.md"], &[], &path_list),
		["b.md", "c/d.md"]
	);
	assert_eq!(
		selected(&["!a.md", "*.md"], &["b.md"], &path_list),
		["c/d.md"]
	);
}

#[test]
fn negation_in_exclude_gives_back() {
	let path_list = ["vendor/a", "vendor/keep", "b"];
	assert_eq!(
		selected(&["**"], &["vendor", "!vendor/keep"], &path_list),
		["vendor/keep", "b"]
	);
}

#[test]
fn negation_only_acts_in_its_own_list() {
	let cache = GlobCache::default();
	let rule = FileRule::layered(
		&cache,
		&owned(&["**"]),
		&[
			&PathChoice::from(owned(&["*.md", "!a.md"])),
			&PathChoice::from(owned(&["docs", "vendor", "!vendor/b.md"])),
		],
		&Arc::default(),
	)
	.unwrap();
	assert!(rule.selects(Path::new("a.md")));
	assert!(!rule.selects(Path::new("b.md")));
	assert!(!rule.selects(Path::new("docs/a.md")));
	assert!(!rule.selects(Path::new("vendor/b.md")));
	assert!(!rule.selects(Path::new("vendor/a.md")));
	let include_only = FileRule::layered(
		&cache,
		&owned(&["**", "!vendor/b.rs"]),
		&[&PathChoice::from(owned(&["vendor", "!vendor/b.rs"]))],
		&Arc::default(),
	)
	.unwrap();
	assert!(!include_only.selects(Path::new("vendor/b.rs")));
}

#[test]
fn escaped_exclamation_mark_is_a_name() {
	assert_eq!(selected(&["\\!a"], &[], &["!a", "a"]), ["!a"]);
}

#[test]
fn path_that_is_not_utf8() {
	let path = Path::new(OsStr::from_bytes(b"dx/\xff\xfe.sh"));
	assert!(rule(&["*.sh"], &[]).selects(path));
	assert!(rule(&["dx/**"], &[]).selects(path));
	assert!(rule(&["dx/*"], &[]).selects(path));
	assert!(rule(&["**"], &[]).selects(path));
	assert!(!rule(&["**"], &["dx"]).selects(path));
	assert!(!rule(&["*.md"], &[]).selects(path));
}

#[test]
fn letter_of_several_bytes() {
	assert_eq!(
		selected(&["\u{e9}*"], &[], &["\u{e9}t\u{e9}", "ete"]),
		["\u{e9}t\u{e9}"]
	);
}

#[test]
fn invalid_pattern() {
	let error = |text: &str| FileRule::new(&owned(&[text]), &[]).unwrap_err();
	assert_eq!(error("a//b"), "pattern 'a//b' holds an empty folder name");
	assert_eq!(
		error("../a"),
		"pattern '../a' leaves the repo, patterns are relative to its root"
	);
	for text in ["", "!", "/", ".", "./"] {
		assert!(error(text).contains("names no file"), "{text}");
	}
	assert!(error("[\u{e9}]").contains("write {a,b} instead"));
	assert_eq!(selected(&["{\u{e9},a}"], &[], &["\u{e9}", "b"]), ["\u{e9}"]);
	assert!(error("[a").starts_with("pattern '[a' is not valid: "));
	assert_eq!(
		FileRule::new(&[], &owned(&["{a"])).map(drop),
		Err(error("{a"))
	);
}

#[test]
fn no_include_selects_nothing() {
	assert!(!FileRule::default().selects(Path::new("a")));
	assert!(!rule(&[], &[]).selects(Path::new("a")));
}

fn shebang_rule(program_list: &[&str]) -> FileRule {
	FileRule {
		shebang_list: owned(program_list),
		..rule(&["*.sh", "named"], &["vendor"])
	}
}

#[test]
fn shebang_is_needed_only_when_it_can_decide() {
	let rule = shebang_rule(&["sh"]);
	assert!(rule.needs_shebang(Path::new("bin/run"), true));
	assert!(rule.needs_shebang(Path::new(".envrc"), true));
	assert!(rule.needs_shebang(Path::new("bin/run"), false));
	assert!(rule.needs_shebang(Path::new("bin/tool-1.2"), true));
	assert!(!rule.needs_shebang(Path::new("bin/tool-1.2"), false));
	assert!(rule.needs_shebang(Path::new(".bash.local"), false));
	assert!(!rule.needs_shebang(Path::new("vendor/run"), true));
	assert!(!rule.needs_shebang(Path::new("bin/named"), true));
	assert!(!shebang_rule(&[]).needs_shebang(Path::new("bin/run"), true));
}

#[test]
fn shebang_selects_by_interpreter() {
	let rule = shebang_rule(&["sh", "bash", "python"]);
	for line in [
		"#!/bin/sh",
		"#!/bin/sh -e",
		"#! /bin/sh",
		"#!/usr/bin/env bash",
		"#!/usr/bin/env -S bash -e\n",
		"#!/usr/bin/env -Sbash -e",
		"#!/usr/bin/env --split-string=bash -e",
		"#!/usr/bin/env -i -u HOME A=b bash",
		"#!/nix/store/0c1-bash-5.3/bin/bash\r\n",
		"#!/usr/bin/python3.12",
		"#!sh\necho",
		"#!/bin/busybox sh",
		"#!/usr/bin/env busybox sh",
		"#!/usr/bin/env -a name bash",
		"#!/usr/bin/env -S uv run --script",
		"# shellcheck shell=bash",
		"# license\n\n#shellcheck disable=SC2034 shell=\"sh\" # why\n",
		"#!/usr/bin/env nix-shell\n#!nix-shell -i bash\n# shellcheck shell=bash",
		"# shellcheck shell=busybox",
		"#!/usr/bin/env -S \"bash\" -e",
		"#!/usr/bin/env -S'bash' -e",
		"#!/usr/bin/env -iSbash -e",
		"#!/usr/bin/env -vSbash",
		"#!/usr/bin/env -i0vS bash",
	] {
		assert!(rule.shebang_selects(line.as_bytes()), "{line}");
	}
}

#[test]
fn shebang_of_another_program_selects_nothing() {
	let rule = shebang_rule(&["sh", "bash", "python"]);
	for line in [
		"",
		"sh",
		"#!",
		"#!  ",
		"#!/bin/zsh",
		"#!/bin/shell",
		"#!/usr/bin/env",
		"#!/usr/bin/env -u bash",
		"#!/usr/bin/env -uSbash",
		"#!/usr/bin/env fish bash",
		"echo #!/bin/sh",
		"\n#!/bin/sh",
		"#!/bin/busybox awk",
		"#!/usr/bin/env uv",
		"# shellcheck shell=zsh",
		"# shellcheck # shell=bash",
		"# not shellcheck shell=bash",
	] {
		assert!(!rule.shebang_selects(line.as_bytes()), "{line}");
	}
	assert!(!rule.shebang_selects(b"#!/bin/\xff"));
}
