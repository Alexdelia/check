use std::io;
use std::path::Path;

use crate::test_support::sample_load::{failure, failure_of};
use crate::{FILE_NAME, load};

fn report(sample_list: &[&str]) -> String {
	sample_list
		.iter()
		.map(|text| format!("{text}\n=> {error}", error = failure(text)))
		.collect::<Vec<_>>()
		.join("\n\n")
}

#[test]
fn unknown_name() {
	let shown = report(&[
		"presets = [\"newline\"]",
		"command = [\"x\"]",
		"zzzzzz = 1",
		"[shell]\nnixx = true",
		"[shell]\nnix = true\npreset = [\"newline\"]",
		"[hook]\nfixes = true",
		"[check.x]\ncommand = [\"x\"]\nfiles = [\"*.sh\"]",
		"[check.x]\ncommand = [\"x\"]\nargs = [\"y\"]",
		"[check.x]\ncomand = [\"x\"]",
		"[check.x]\ncommand = [\"x\"]\ncwd = \"a\"",
		"[check.shell-lint]\nlimit = 3",
		"[check.limit]\nlimt = 3",
		"preset = [\"newline\", \"shel-lint\"]",
		"preset = [\"zzzzzz\"]",
		"[check.x]\npreset = \"tidi\"",
		"[check.shell-lnt]\nhint = \"a\"",
		"[check.zzzzzz]\nhint = \"a\"",
		"[check.zzzzzz]\nenable = false",
		"[check.x]\ncommand = [\"x\"]\nparser = \"shelcheck\"",
		"[check.x]\ncommand = [\"x\"]\nparser = \"zzzzzz\"",
		"[check.x]\ncommand = [\"x\"]\nparser = { regex = \"a\" }",
		"[check.x]\ncommand = [\"x\"]\nstage = \"pre-commit\"",
		"[check.x]\ncommand = [\"x\", \"{files}\"]",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn every_wrong_check_is_told_at_once() {
	insta::assert_snapshot!(failure(
		"[check.a]\ncommand = [\"a\"]\nfile = [\"*\"]\n[check.b]\nformat = [\"b\"]\n[check.c]\ncommand = []\n"
	));
}

#[test]
fn wrong_type() {
	let shown = report(&[
		"base = 1",
		"exclude = \"vendor\"",
		"preset = \"newline\"",
		"preset = [\"newline\", 1]",
		"check = true",
		"[[check]]\nname = \"x\"",
		"[check]\nx = true",
		"[hook]\nfix = \"yes\"",
		"shell = true",
		"[check.x]\ncommand = \"x --all\"",
		"[check.x]\ncommand = [\"x\", 1.5]",
		"[check.x]\ncommand = [\"x\"]\nfile = \"*.sh *.bash\"",
		"[check.x]\ncommand = [\"x\"]\nenv = [\"A=1\"]",
		"[check.x]\ncommand = [\"x\"]\nenv = { A = 1 }",
		"[check.x]\ncommand = [\"x\"]\ncache = 24",
		"[check.x]\ncommand = [\"x\"]\nslot = \"2\"",
		"[check.x]\ncommand = [\"x\"]\npass_exit = 1",
		"[check.x]\ncommand = [\"x\"]\nvariant = [\"--a\"]",
		"[check.x]\ncommand = [\"x\"]\nparser = 1",
		"[check.x]\ncommand = [\"x\"]\nparser = {}",
		"[check.x]\ncommand = [\"x\"]\nparser = { pattern = \"(?<message>a)\", other = 1 }",
		"[check.x]\ncommand = [\"x\"]\ntimeout = 10",
		"[check.x]\ncommand = [\"x\"]\nlane = 2026-01-01",
		"[check.x.y]\ncommand = [\"x\"]",
		"[check.x]\ncommand = [\"x\"]\noption = { a = 1 }",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn wrong_value() {
	let shown = report(&[
		"base = \"--all\"",
		"base = \"a b\"",
		"timeout = \"0s\"",
		"timeout = \"10 minutes\"",
		"exclude = [\"!a\"]",
		"exclude = [\"[a\"]",
		"exclude = [\"../a\"]",
		"exclude = [\"a\", \"src/**.rs\"]",
		"preset = [\"newline\", \"newline\"]",
		"[shell]\nattribute = \"ci\"",
		"[shell]\nnix = true\ninput = [\"!a\"]",
		"[check.X]\ncommand = [\"x\"]",
		"[check.fix]\ncommand = [\"x\"]",
		"[check.x]\ncommand = []",
		"[check.x]\ncommand = [\"\"]",
		"[check.x]\ncommand = [\"a\\u0000\"]",
		"[check.x]\ncommand = [\"x\"]\nfile = []",
		"[check.x]\ncommand = [\"x\"]\nslot = 0",
		"[check.x]\ncommand = [\"x\"]\npass_exit = [256]",
		"[check.x]\ncommand = [\"x\"]\npass_exit = []",
		"[check.x]\ncommand = [\"x\"]\nfinding_exit = [1, 0]",
		"[check.x]\ncommand = [\"x\"]\nvariant = []",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"../a\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \".\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"..\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"*.json\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"package?.json\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"[ab].json\"",
		"[check.x]\ncommand = [\"x\"]\nmarker = \"{a,b}.json\"",
		"[check.x]\ncommand = [\"x\"]\npass_env = [\"A=1\"]",
		"[check.x]\ncommand = [\"x\"]\npass_env = [\"A B\"]",
		"[check.x]\ncommand = [\"x\"]\nenv = { \"A=\" = \"1\" }",
		"[check.x]\ncommand = [\"x\"]\ndirectory = \"/a\"",
		"[check.x]\ncommand = [\"x\"]\nprogram = [\"a\", \"a\"]",
		"[check.x]\ncommand = [\"x\"]\nparser = { pattern = \"(\" }",
		"[check.x]\ncommand = [\"x\"]\nlane = \" \"",
		"[check.shell-lint]\nconfig = \"absent.toml\"",
		"[check.shell-lint]\nconfig = \"broken.toml\"",
		"[check.limit]\nlimit = \"many\"",
		"[check.limit]\nlimit = 99999999999999999999",
		"preset = [\"pattern\"]",
		"preset = [\"reader\"]",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn key_without_a_meaning() {
	let shown = report(&[
		"[check.newline]\nfix = [\"x\"]",
		"[check.newline]\nenv = { A = \"1\" }",
		"[check.message]\nfile = [\"a\"]",
		"[check.message]\nstage = \"commit\"",
		"[check.x]\ncommand = [\"x\"]\nfile = [\"a\"]\nstage = \"message\"",
		"[check.x]\nformat = [\"x\"]\nstage = \"message\"",
		"[check.x]\ncommand = [\"x\"]\nargument = [\"y\"]",
		"[check.x]\ncommand = [\"x\"]\nconfig = \"a\"",
		"[check.x]\nformat = [\"x\"]\nfix = [\"x\"]",
		"[check.x]\nformat = [\"x\"]\nargument = [\"x\"]",
		"[check.tidy]\nparser = \"gcc\"",
		"[check.tidy]\nargument = [\"-a\"]",
		"[check.tidy]\nconfig = \"a\"",
		"[check.unit-test]\nvariant = [[\"a\"]]",
		"[check.suite]\nfile = [\"a\"]",
		"[check.web]\nfile = [\"a\"]",
		"[check.shell-lint]\nmarker = \"a\"",
		"[check.x]\ncommand = [\"x\"]\nfile = [\"a\"]\nmarker = \"a\"",
		"[check.x]\ncommand = [\"x\"]\ndirectory = \"a\"\nmarker = \"a\"",
		"[check.x]\ncommand = [\"x\", \"{file}\"]",
		"[check.x]\ncommand = [\"x\"]\nfix = [\"y\", \"{file}\"]",
		"[check.x]\ncommand = [\"x\", \"{file}\"]\nmarker = \"a\"",
		"[check.suite]\nfix = [\"cargo\", \"{file}\"]",
		"[check.x]\nformat = [\"x\", \"{variant}\"]\ninput = []",
		"[check.x]\nformat = [\"x\", \"-f={variant}\"]\ninput = []",
		"[check.x]\ncommand = [\"x\", \"{variant}\"]",
		"[check.x]\ncommand = [\"x\", \"-f={variant}\"]\nvariant = [[\"a\"]]",
		"[check.x]\ncommand = [\"x\"]\nvariant = [[\"{file}\"]]",
		"[check.shell-lint]\nargument = [\"{file}\"]",
		"[check.x]\nformat = [\"x\", \"-f={file}\"]\ninput = []",
		"[check.x]\ncommand = [\"x\"]\nwarning_fails = true",
		"[check.x]\ncommand = [\"x\"]\nparser = \"raw\"\nwarning_fails = true",
		"[check.x]\ncommand = [\"x\"]\nformat = [\"x\"]",
		"[check.x]\ncommand = [\"x\"]\npreset = \"newline\"",
		"preset = [\"newline\"]\n[check.newline]\ncommand = [\"x\"]",
		"preset = [\"newline\"]\n[check.newline]\npreset = \"tidy\"",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn graph() {
	let shown = report(&[
		"[check.x]\ncommand = [\"x\"]\nafter = [\"y\"]",
		"preset = [\"newline\"]\n[check.x]\ncommand = [\"x\"]\nafter = [\"newlin\"]",
		"[check.x]\ncommand = [\"x\"]\nafter = [\"x\"]",
		"[check.a]\ncommand = [\"x\"]\nafter = [\"b\"]\n[check.b]\ncommand = [\"x\"]\nafter = [\"c\"]\n\
		[check.c]\ncommand = [\"x\"]\nafter = [\"b\"]",
		"[check.x]\ncommand = [\"x\"]\nafter = [\"y\"]\n[check.y]\ncommand = [\"y\"]\nenable = false",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn extend() {
	let sample_list: [&[(&str, &str)]; 7] = [
		&[(FILE_NAME, "extend = \"a.toml\"")],
		&[(FILE_NAME, "extend = [\"a.toml\"]")],
		&[(FILE_NAME, "extend = [\"broken.toml\"]")],
		&[(FILE_NAME, "extend = [\"../a.toml\"]")],
		&[(FILE_NAME, "extend = [\"check.toml\"]")],
		&[
			(FILE_NAME, "extend = [\"a.toml\", \"./a.toml\"]"),
			("a.toml", ""),
		],
		&[
			(FILE_NAME, "extend = [\"a.toml\"]"),
			("a.toml", "extend = []"),
		],
	];
	let shown = sample_list.map(failure_of).join("\n\n");
	insta::assert_snapshot!(shown);
}

#[test]
fn syntax() {
	let shown = report(&[
		"[check.x]\ncommand = [\"x\"\nfile = [\"a\"]",
		"base = \"a\"\nbase = \"b\"",
	]);
	insta::assert_snapshot!(shown);
}

#[test]
fn main_file_that_cannot_be_read() {
	let error = |read: fn() -> io::Result<Option<String>>| {
		load(Path::new(FILE_NAME), &|_| read()).unwrap_err()
	};
	let absent = error(|| Ok(None));
	assert_eq!(absent.to_string(), "check.toml: file does not exist");
	assert_eq!(absent.help.unwrap(), "write one with 'check init'");
	assert_eq!(absent.line, None);
	let denied = error(|| Err(io::Error::from(io::ErrorKind::PermissionDenied)));
	assert_eq!(
		denied.to_string(),
		"check.toml: cannot read: permission denied"
	);
}

#[test]
fn column_counts_letters_not_bytes() {
	assert_eq!(
		failure("[check.x]\nhint = \"\u{e9}\" command = 1"),
		"check.toml:2:12: invalid toml: unexpected key or value, expected newline, `#`"
	);
}
