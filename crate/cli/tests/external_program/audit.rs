use std::env;

use tempfile::TempDir;
use trace::{Journal, KEPT_FILE_COUNT, Supervisor};

use crate::project::{Project, check_program, ended, program_on_path};

#[test]
fn a_file_read_and_not_declared_is_named() {
	let project = Project::new(&[
		(
			"check.toml",
			"[check.reads]\ncommand = [\"bash\", \"-c\", \"cat a.txt b.txt\"]\nmarker = \"check.toml\"\ninput = [\"a.txt\", \"c.txt\"]\n",
		),
		("a.txt", "a\n"),
		("b.txt", "b\n"),
		("c.txt", "c\n"),
	]);
	let ended = project.check(&["audit", "reads"]);
	assert_eq!(ended.code, Some(1_i32), "{ended:?}");
	assert_eq!(ended.output, "undeclared  b.txt\nunread      c.txt\n");
	assert!(ended.error.contains("[check.reads]"), "{ended:?}");
}

#[test]
fn a_recorded_command_has_nothing_to_declare() {
	let project = Project::new(&[
		(
			"check.toml",
			"[check.reads]\ncommand = [\"bash\", \"-c\", \"cat a.txt b.txt\"]\ninput = [\"a.txt\", \"c.txt\"]\n",
		),
		("a.txt", "a\n"),
		("b.txt", "b\n"),
		("c.txt", "c\n"),
	]);
	let ended = project.check(&["audit", "reads"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert_eq!(ended.output, "unread  c.txt\n");
}

#[test]
fn a_check_that_declares_what_it_reads_passes() {
	let project = Project::sample();
	let ended = project.check(&["audit", "word"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert!(ended.output.contains("nothing more"), "{ended:?}");
}

#[test]
fn a_check_without_a_program_has_nothing_to_trace() {
	let ended = Project::sample().check(&["audit", "final-newline"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert!(ended.output.contains("nothing to trace"), "{ended:?}");
}

#[test]
fn no_folder_is_left_behind() {
	let project = Project::sample();
	assert_eq!(project.check(&["audit", "word"]).code, Some(0_i32));
	let clean = project.check(&["cache", "clean"]);
	assert_eq!(clean.code, Some(0_i32), "{clean:?}");
	assert!(!clean.error.contains("kept"), "{clean:?}");
}

#[test]
fn a_formatter_and_the_tests_are_traced_too() {
	let project = Project::new(&[
		(
			"Cargo.lock",
			"version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n",
		),
		(
			"Cargo.toml",
			"[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
		),
		("check.toml", "preset = [\"shfmt\", \"test\"]\n"),
		("data/a.md", "x\n"),
		("other.md", "x\n"),
		("script/a.sh", "#!/usr/bin/env bash\ntrue\n"),
		("src/lib.rs", ""),
		(
			"tests/reads.rs",
			"#[test]\nfn reads() {\n    let end = \"md\";\n    std::fs::read(format!(\"data/a.{end}\")).unwrap();\n}\n",
		),
	]);
	let format = project.check(&["audit", "shfmt"]);
	assert_eq!(format.code, Some(0_i32), "{format:?}");
	assert!(format.output.contains("nothing more"), "{format:?}");
	let test = project.check(&["audit", "test"]);
	assert_eq!(test.code, Some(0_i32), "{test:?}");
	assert_eq!(
		test.output,
		"unread  check.toml\nunread  other.md\nunread  script/a.sh\n"
	);
	assert!(!project.root().join("target").exists());
}

#[test]
fn a_check_that_fails_is_told_and_still_audited() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	let ended = project.check(&["audit", "word"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert!(ended.error.contains("word failed"), "{ended:?}");
}

#[test]
fn an_audit_that_cannot_be_done_says_why() {
	let project = Project::new(&[(
		"check.toml",
		"[check.empty]\ncommand = [\"true\"]\nfile = [\"*.none\"]\ninput = []\n",
	)]);
	let empty = project.check(&["audit", "empty"]);
	assert_eq!(empty.code, Some(0_i32), "{empty:?}");
	assert!(empty.output.contains("no file matches"), "{empty:?}");
	let folder = TempDir::new().expect("no temporary folder");
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT).expect("no supervisor");
	let supervised = supervisor.expect(&Journal::default());
	let program = check_program().display().to_string();
	let mut line = vec!["launcher"];
	for word in supervised.word_list() {
		line.extend(["--word", word.to_str().expect("not text")]);
	}
	line.extend(["--", &program, "audit", "empty"]);
	let untraced = project.check(&line);
	assert_eq!(untraced.code, Some(69_i32), "{untraced:?}");
	assert!(
		untraced.error.contains("another tracer already watches"),
		"{untraced:?}"
	);
}

#[test]
fn an_audit_says_that_it_builds_the_dev_shell() {
	let project = Project::new(&[
		(
			"check.toml",
			"[shell]\nnix = true\n\n[check.reads]\ncommand = [\"cat\", \"a.txt\"]\ninput = [\"a.txt\"]\n",
		),
		("a.txt", "a\n"),
		("flake.lock", "{}\n"),
		("flake.nix", "{ }\n"),
	]);
	let bash = program_on_path("bash");
	project.write_script(
		"bin/nix",
		&format!("#!{bash}\nexit 1\n", bash = bash.display()),
	);
	let mut folder_list = vec![project.root().join("bin")];
	folder_list.extend(env::split_paths(&env::var_os("PATH").unwrap()));
	let ended = ended(
		project
			.command(&project.root())
			.env("PATH", env::join_paths(folder_list).unwrap())
			.args(["audit", "reads"]),
	);

	assert!(ended.error.contains("building the dev shell"), "{ended:?}");
}

#[test]
fn process_that_holds_the_output_of_the_command_does_not_hold_the_audit() {
	let project = Project::new(&[
		(
			"check.toml",
			"[check.holds]\ncommand = [\"bash\", \"-c\", \"(sleep 15; echo late >late.txt) & cat a.txt\"]\ninput = [\"a.txt\"]\n",
		),
		("a.txt", "a\n"),
	]);
	let ended = project.check(&["audit", "holds"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert!(!project.root().join("late.txt").exists());
}
