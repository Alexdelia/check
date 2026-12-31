use std::env::{join_paths, split_paths, var_os};
use std::fs;
use std::iter::once;
use std::os::unix::fs::symlink;

use assert_cmd::Command;

use crate::project::{Project, ended, program_on_path};

const HOOK_FILE: &str = "\
repos:
- repo: local
  hooks:
  - id: search
    language: system
    entry: grep -i needle
    files: ^doc/
  - id: gone
    language: system
    entry: no-such-program
";

#[test]
fn a_shell_repository_goes_red_then_green_then_stored() {
	let project = Project::new(&[
		("script/a.sh", "#!/usr/bin/env bash\necho $1"),
		("README.md", "# title\n"),
	]);
	let init = project.check(&["init"]);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(project.read("check.toml").contains("shellcheck"));
	project.commit();
	let red = project.check(&["--full"]);
	assert_eq!(red.code, Some(1_i32), "{red:?}");
	assert!(red.output.contains("script/a.sh:2"), "{red:?}");
	project.write("script/a.sh", "#!/usr/bin/env bash\necho \"$1\"");
	let green = project.check(&["--full", "--fix"]);
	assert_eq!(green.code, Some(0_i32), "{green:?}");
	assert!(project.read("script/a.sh").ends_with("\"$1\"\n"));
	let stored = project.check(&["--full"]);
	assert_eq!(stored.code, Some(0_i32), "{stored:?}");
	assert!(stored.output.contains("CACHE"), "{stored:?}");
}

#[test]
fn an_existing_file_is_never_changed() {
	let project = Project::sample();
	let before = project.read("check.toml");
	let refused = project.check(&["init"]);
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
	assert!(refused.error.contains("check init --print"), "{refused:?}");
	assert_eq!(project.read("check.toml"), before);
	assert_eq!(project.check(&["init", "--print"]).code, Some(0_i32));
	assert_eq!(project.read("check.toml"), before);
}

#[test]
fn printing_writes_nothing_and_warns_apart() {
	let project = Project::new(&[(".pre-commit-config.yaml", HOOK_FILE), ("doc/a.md", "x\n")]);
	let printed = project.check(&["init", "--print"]);
	assert_eq!(printed.code, Some(0_i32), "{printed:?}");
	assert!(
		printed
			.output
			.contains("[check.search]\ncommand = [\"grep\", \"-i\", \"needle\"]"),
		"{printed:?}"
	);
	assert!(printed.output.contains("no-such-program"), "{printed:?}");
	assert!(
		printed
			.error
			.contains("not on the PATH: gone (no-such-program)"),
		"{printed:?}"
	);
	assert!(!project.root().join("check.toml").exists());
}

#[test]
fn what_is_written_is_accepted_by_a_run() {
	let project = Project::new(&[
		(".pre-commit-config.yaml", HOOK_FILE),
		("a.toml", "a = 1\n"),
		("doc/a.md", "needle\n"),
	]);
	assert_eq!(project.check(&["init"]).code, Some(0_i32));
	assert_eq!(project.check(&["list"]).code, Some(0_i32));
	let run = project.check(&["--full"]);
	assert_eq!(run.code, Some(69_i32), "{run:?}");
	assert!(run.output.contains("no-such-program not found"), "{run:?}");
}

#[test]
fn a_folder_without_git_is_read_from_the_disk() {
	let project = Project::bare(&[("script/a.sh", "#!/usr/bin/env bash\necho hi\n")]);
	let init = ended(project.command(&project.root()).args(["init", "--print"]));
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(init.output.contains("shellcheck"), "{init:?}");
}

#[test]
fn a_suggestion_that_lacks_a_second_program_is_not_written_and_named() {
	let project = Project::new(&[
		(".github/workflows/a.yml", "on: push\n"),
		("a.py", "a = 1\n"),
		("flake.nix", "{ }\n"),
	]);
	project.write_script("bin/actionlint", "");
	project.write_script("bin/ty", "");
	symlink(program_on_path("git"), project.root().join("bin/git")).expect("no link");
	let init = ended(
		project
			.command(&project.root())
			.env("PATH", project.root().join("bin"))
			.env("CHECK_SHELL", "inherit")
			.args(["init", "--print"]),
	);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(!init.output.contains("\"ty\""), "{init:?}");
	assert!(!init.output.contains("actionlint"), "{init:?}");
	for name in ["actionlint (shellcheck)", "nix-flake (nix)", "ty (python3)"] {
		assert!(init.error.contains(name), "{name}: {init:?}");
	}
}

#[test]
fn a_folder_with_nothing_to_judge_is_told() {
	let init = Project::bare(&[]).check(&["init"]);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(init.error.contains("check list --preset"), "{init:?}");
	assert!(!init.output.contains("check --full"), "{init:?}");
}

#[test]
fn a_dev_shell_that_does_not_build_writes_nothing_and_names_a_way_out() {
	let project = Project::new(&[("flake.nix", "{ outputs = _: { devShells = { }; }; }\n")]);
	let folder = project.fake_program(
		"nix",
		"printf 'error:\\n  at /nowhere:1:1\\n  error: Refusing it.\\n    allow it so\\n' >&2\nexit 1\n",
	);
	let known = var_os("PATH").expect("PATH is unset");
	let path = join_paths(once(folder).chain(split_paths(&known))).expect("not a PATH");
	let init = ended(
		project
			.command(&project.root())
			.arg("init")
			.env("PATH", &path),
	);
	assert_eq!(init.code, Some(1_i32), "{init:?}");
	assert!(!project.root().join("check.toml").exists());
	for text in [
		"the dev shell does not build: refusing it allow it so",
		"env 'CHECK_SHELL=inherit' check init",
	] {
		assert!(init.error.contains(text), "{text}: {init:?}");
	}
	let by_hand = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", "env 'CHECK_SHELL=inherit' check init"]),
	);
	assert_eq!(by_hand.code, Some(0_i32), "{by_hand:?}");
	assert!(project.read("check.toml").contains("nix = true"));
}

#[test]
fn a_machine_without_nix_uses_its_own_programs_and_says_so() {
	let project = Project::new(&[
		("flake.nix", "{ outputs = _: { devShells = { }; }; }\n"),
		("a.sh", "true\n"),
	]);
	let empty = project.outside("empty");
	fs::create_dir_all(&empty).expect("no folder");
	symlink(program_on_path("git"), empty.join("git")).expect("no link");
	let init = ended(
		project
			.command(&project.root())
			.arg("init")
			.env("PATH", &empty),
	);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	assert!(init.error.contains("nix is not on the PATH"), "{init:?}");
	assert!(!project.read("check.toml").contains("[shell]"), "{init:?}");
}

#[test]
fn a_rust_nix_and_bash_repository_goes_red_then_green_then_stored() {
	let project = Project::new(&[
		(
			"Cargo.lock",
			"version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n",
		),
		(
			"Cargo.toml",
			"[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
		),
		("flake.nix", "{ outputs = _:   { }; }\n"),
		(
			"script/a.sh",
			"#!/usr/bin/env bash\nif true; then\n  echo hi\nfi\n",
		),
		("src/lib.rs", "pub fn  one() -> u8 { 1 }\n"),
	]);
	let check = |argument_list: &[&str]| {
		ended(
			project
				.command(&project.root())
				.env("CHECK_SHELL", "inherit")
				.args(argument_list),
		)
	};
	let init = check(&["init"]);
	assert_eq!(init.code, Some(0_i32), "{init:?}");
	let setting = project.read("check.toml");
	for name in ["clippy", "nixfmt", "rustfmt", "shellcheck", "shfmt", "test"] {
		assert!(setting.contains(&format!("\"{name}\"")), "{setting}");
	}
	project.commit();
	let red = check(&["--full", "--stage", "commit"]);
	assert_eq!(red.code, Some(1_i32), "{red:?}");
	for name in ["nixfmt", "rustfmt", "shfmt"] {
		assert!(
			red.output.contains(&format!("KO {name}")),
			"{name}: {red:?}"
		);
	}
	let green = check(&["--full", "--stage", "commit", "--fix"]);
	assert_eq!(green.code, Some(0_i32), "{green:?}");
	assert_eq!(
		project.read("src/lib.rs"),
		"pub fn one() -> u8 {\n    1\n}\n"
	);
	let stored = check(&["--full", "--stage", "commit"]);
	assert_eq!(stored.code, Some(0_i32), "{stored:?}");
	assert!(stored.output.starts_with("OK 0|0/0 CACHE"), "{stored:?}");
}

#[test]
fn hook_of_a_wrong_shape_ends_with_1() {
	let project = Project::new(&[(
		".pre-commit-config.yaml",
		"repos:\n- repo: local\n  hooks:\n  - id: lost\n    entry: [x]\n  - {id: kept, language: system, entry: grep -v x}\n",
	)]);
	let init = project.check(&["init"]);
	assert_eq!(init.code, Some(1_i32), "{init:?}");
	assert!(
		init.error
			.contains("not checked, lost: not translated, line 5: `entry`"),
		"{init:?}"
	);
	assert!(
		project.read("check.toml").contains("[check.kept]"),
		"{init:?}"
	);
}

#[test]
fn hook_file_that_is_no_yaml_writes_nothing_and_names_the_place() {
	let project = Project::new(&[(
		".pre-commit-config.yaml",
		"repos:\n- repo: local\n  hooks:\n\t- id: a\n",
	)]);
	for argument_list in [&["init"][..], &["init", "--print"][..]] {
		let init = project.check(argument_list);
		assert_eq!(init.code, Some(78_i32), "{init:?}");
		assert!(
			init.error.contains(".pre-commit-config.yaml:4:"),
			"{init:?}"
		);
		assert!(init.error.contains("move it away"), "{init:?}");
		assert!(!project.root().join("check.toml").exists());
	}
}

#[test]
fn a_pattern_written_in_bytes_finds_them() {
	let project = Project::new(&[
		(
			".pre-commit-config.yaml",
			"repos:\n- repo: local\n  hooks:\n  - id: space\n    language: pygrep\n    entry: '\\xc2\\xa0|\\xe2\\x80[\\x8b-\\x8f]'\n",
		),
		("a.txt", "a\u{a0}b\n"),
		("b.txt", "fine\n"),
		("c.txt", "a\u{200b}b\n"),
	]);
	assert_eq!(project.check(&["init"]).code, Some(0_i32));
	let run = project.check(&["space"]);
	assert_eq!(run.code, Some(1_i32), "{run:?}");
	for (name, is_found) in [("a.txt", true), ("b.txt", false), ("c.txt", true)] {
		assert_eq!(run.output.contains(name), is_found, "{name}: {run:?}");
	}
}
