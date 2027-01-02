use std::ffi::OsStr;

use rewrite::Applied;
use verdict::JudgeEnd;

use crate::program::assert_on_path;
use crate::project::Project;

const BAD: &str = "if true; then\n  echo a\nfi\n";
const SETTING: &str = "preset = [\"shfmt\"]\n";

fn repaired(project: &Project, name: &str) -> String {
	let check = project.check(SETTING);
	for change in project.judge(&check, &[OsStr::new(name)]).change_list {
		assert_eq!(change.apply(project.place()).unwrap(), Applied::Written);
	}
	String::from_utf8(project.read(name)).unwrap()
}

#[test]
fn file_the_project_ignores_keeps_its_bytes() {
	assert_on_path("shfmt");
	let project = Project::new();
	project.write(
		".editorconfig",
		concat!(
			"root = true\n[*.sh]\nindent_style = space\nindent_size = 3\n",
			"[vendor/**]\nignore = true\n[[shell]]\nindent_style = space\nindent_size = 5\n",
		),
	);
	for name in ["vendor/a b.sh", "vendor/tool", "own.sh", "bin/tool"] {
		project.write(name, format!("#!/bin/sh\n{BAD}"));
	}
	project.write("vendor/blank.sh", "\n\n");

	assert_eq!(
		repaired(&project, "vendor/a b.sh"),
		format!("#!/bin/sh\n{BAD}")
	);
	assert_eq!(
		repaired(&project, "vendor/tool"),
		format!("#!/bin/sh\n{BAD}")
	);
	assert_eq!(repaired(&project, "vendor/blank.sh"), "\n\n");
	assert!(repaired(&project, "own.sh").contains("\n     echo a\n"));
	assert!(repaired(&project, "bin/tool").contains("\n     echo a\n"));
}

#[test]
fn name_of_a_file_picks_the_shell() {
	assert_on_path("shfmt");
	let project = Project::new();
	for (name, content) in [
		(".envrc", "a=(1   2)\n"),
		("a.bats", "@test \"a\" {\n  true\n}\n"),
		("a.mksh", "if true; then\n  echo a\nfi\n"),
		("bin/list", "#!/usr/bin/env bash\na=(1   2)\n"),
	] {
		project.write(name, content);
		let found = repaired(&project, name);
		assert_ne!(found, content, "{name}");
		assert!(!found.contains("  "), "{name}: {found}");
	}
}

#[test]
fn program_that_is_too_old_writes_nothing() {
	let project = Project::new();
	project.write("a.sh", BAD);
	project.write_program(
		"shfmt",
		concat!(
			"case $1 in\n--version) echo v3.7.0 ;;\n",
			"*) echo 'flag provided but not defined: -apply-ignore' >&2; exit 2 ;;\nesac\n",
		),
	);

	let rewrite = project.judge(&project.check(SETTING), &[OsStr::new("a.sh")]);

	let JudgeEnd::Broken(breakage) = rewrite.judgment.end else {
		panic!("{rewrite:?}");
	};
	assert_eq!(
		breakage.message,
		"shfmt 3.7.0 is too old, 3.8 or newer is needed"
	);
	assert_eq!(project.read("a.sh"), BAD.as_bytes());
}
