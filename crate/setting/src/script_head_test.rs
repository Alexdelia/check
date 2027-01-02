use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::{FileRule, PatternSet, may_be_script, script_head};

fn rule(program_list: &[&str]) -> FileRule {
	FileRule {
		shebang_list: program_list.iter().map(|&name| name.to_owned()).collect(),
		..FileRule::default()
	}
}

#[test]
fn head_ends_at_the_first_command() {
	for (content, head) in [
		("", ""),
		("echo\n# a\n", ""),
		("#!/bin/sh\n\n  # a\n\techo\n# b\n", "#!/bin/sh\n\n  # a\n"),
		("\u{feff}#!/bin/sh\r\necho", "#!/bin/sh\r\n"),
		("# a", "# a"),
	] {
		assert_eq!(script_head(content.as_bytes()), head.as_bytes());
	}
	let endless = [b"#!/bin/sh\n#".to_vec(), vec![0; 1 << 20]].concat();
	assert_eq!(script_head(&endless).len(), 64 * 1024);
}

#[test]
fn name_says_whether_the_first_line_is_read() {
	for name in ["bin/run", ".envrc", ".bash.local", "a b"] {
		assert!(may_be_script(Path::new(name), false), "{name}");
	}
	assert!(may_be_script(Path::new(OsStr::from_bytes(b"\xff")), false));
	for name in ["tool-1.2", "deploy.prod", "a.sh.in"] {
		assert!(!may_be_script(Path::new(name), false), "{name}");
		assert!(may_be_script(Path::new(name), true), "{name}");
	}
}

#[test]
fn shell_behind_a_launcher_is_passed_on() {
	let shell = rule(&["bash", "sh"]);
	for head in [
		"#!/usr/bin/with-contenv bash",
		"#!/usr/bin/env nix-shell\n#!nix-shell -i bash -p jq",
		"#!/usr/bin/env nix-shell\n#! nix-shell -p jq -i /bin/sh",
		"#!/usr/bin/env -S nix shell nixpkgs#jq --command bash",
		"#!/usr/bin/env nix-shell\n\n# build the docs\n#!nix-shell -i bash -p jq",
		"#!/usr/bin/env nix-shell\n#!nix-shell -p jq --run \"bash x\"",
		"#!/usr/bin/env nix-shell\n#!nix-shell -p jq -i \"bash -e\"",
		"#!/usr/bin/bash-static",
		"#!/usr/local/bin/bash-5.2-static",
		"#!bash.exe",
		"#!/bin/rbash",
		"#!/usr/bin/env yash",
		"#!/bin/oksh",
		"#!/bin/lksh",
		"#!/bin/pdksh",
		"#!/bin/posh -e",
		"#!/usr/bin/with-contenv yash",
		"#!/usr/bin/env -S docker run -i --rm alpine sh",
		"#!/usr/bin/env -S docker run -i --rm nixos/nix sh",
		"#!/usr/bin/env -S kubectl exec -i pod -- bash",
		"#!/usr/bin/env -S sudo -i -u root bash",
		"#!/usr/bin/env -S sudo -u root yash",
		"#!/usr/bin/env -i sudo bash",
		"#!/usr/bin/env -i A=b sudo bash",
		"#!/usr/bin/env -S sudo nix shell nixpkgs#jq -c bash",
		"#!/usr/bin/env -S nix develop --command sudo -u root bash",
		"#!/usr/bin/env nix-shell\n#!nix-shell -p jq --run \"set -e; bash x\"",
		"#!/usr/bin/env nix-shell\n#!nix-shell -p jq --run 'cd a;bash x'",
		"#!/usr/bin/env nix-shell\n#!nix-shell --command \"exec bash x\" -p jq",
		"#!/usr/bin/env -S ssh host bash",
		"#!/usr/bin/env -S sudo bash\n#!nix-shell -i python3",
	] {
		assert!(shell.passes_on(head.as_bytes()), "{head}");
		assert!(!shell.shebang_selects(head.as_bytes()), "{head}");
	}
}

#[test]
fn known_shell_and_other_program_are_not_passed_on() {
	let shell = rule(&["bash", "sh"]);
	for head in [
		"#!/bin/bash",
		"#!/usr/bin/env zsh",
		"#!/bin/zsh-5.9",
		"#!/usr/bin/fish",
		"#!/bin/tcsh -f",
		"#!/usr/bin/env tclsh",
		"#!/usr/bin/env -S make -f build.sh",
		"#!/usr/bin/python3",
		"# a\n#!nix-shell -i bash",
		"#!/usr/bin/env nix-shell\n#!nix-shell -i python3 -p python3 bash",
		"#!/usr/bin/env -S nix-shell -p bash\n#!nix-shell -i python3",
		"#!/usr/bin/env nix-shell\n#!nix-shell --run \"python3 x\" -p bash",
		"#!/usr/bin/env mongosh",
		"#!/usr/bin/env gosh",
		"#!/usr/bin/scsh -s",
		"#!/usr/bin/env -S git push",
		"#!/usr/bin/env -S git stash",
		"#!/usr/bin/env -S cargo publish",
		"#!/usr/bin/env -S deno run --user josh",
		"#!/usr/bin/env -S ssh host",
		"#!/usr/bin/with-contenv bash\n# shellcheck shell=bash",
		"# bash",
		"",
	] {
		assert!(!shell.passes_on(head.as_bytes()), "{head}");
	}
}

#[test]
fn directive_counts_for_shells_only() {
	let directive = b"# shellcheck shell=python";

	assert!(!rule(&["python"]).shebang_selects(directive));
}

#[test]
fn script_outside_of_the_folders_is_known_as_left_out() {
	let everywhere = rule(&["sh"]);
	let nowhere = FileRule {
		script_folder: Some(PatternSet::default()),
		..everywhere.clone()
	};
	let path = Path::new("bin/run");

	assert!(everywhere.needs_shebang(path, false));
	assert!(!everywhere.leaves_script_out(path, false));
	assert!(!nowhere.needs_shebang(path, false));
	assert!(nowhere.leaves_script_out(path, false));
	assert!(!nowhere.leaves_script_out(Path::new("bin/run.txt"), false));
}

#[test]
fn directive_never_chooses_a_file_for_a_formatter() {
	let linter = rule(&["bash", "sh"]);
	let formatter = FileRule {
		rewrites: true,
		..linter.clone()
	};
	for head in [
		"# shellcheck shell=bash\n",
		"#!/bin/false\n# shellcheck shell=bash\n",
		"#!/bin/zsh\n# shellcheck shell=bash\n",
		"#!/usr/bin/env -S zsh -f\n# shellcheck shell=bash\n",
		"#!/usr/bin/env nix-shell\n#!nix-shell -i fish\n# shellcheck shell=bash\n",
	] {
		assert!(linter.shebang_selects(head.as_bytes()), "{head}");
		assert!(!formatter.shebang_selects(head.as_bytes()), "{head}");
		assert!(!formatter.passes_on(head.as_bytes()), "{head}");
	}
	let launched = b"#!/usr/bin/with-contenv bash\n# shellcheck shell=bash\n";
	assert!(linter.shebang_selects(launched) && !linter.passes_on(launched));
	assert!(!formatter.shebang_selects(launched) && formatter.passes_on(launched));
	assert!(formatter.shebang_selects(b"#!/bin/sh\n# shellcheck shell=bash\n"));
}
