use std::fmt::Write as _;

use assert_cmd::Command;

use crate::project::{Project, ended};

const CHECK_COUNT: usize = 90;
const FILE_COUNT: usize = 200;

#[test]
fn a_machine_that_allows_few_open_files_loses_no_verdict() {
	let mut setting = String::new();
	for number in 0..CHECK_COUNT {
		writeln!(
			setting,
			"[check.many-{number}]\ncommand = [\"bash\", \"-c\", \": {number}\"]\ninput = [\"a.txt\"]"
		)
		.expect("not written");
	}
	let project = Project::new(&[("a.txt", "a\n"), ("check.toml", &setting)]);
	let run = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", "ulimit -n 64 && check --full"]),
	);
	assert_eq!(run.code, Some(0_i32), "{run:?}");
	assert!(
		run.output
			.contains(&format!("OK {CHECK_COUNT}|0/{CHECK_COUNT}")),
		"{run:?}"
	);
}

#[test]
fn a_machine_that_allows_few_open_files_repairs_every_file() {
	let project = Project::new(&[("check.toml", "preset = [\"final-newline\"]\n")]);
	for number in 0..FILE_COUNT {
		project.write(&format!("{number}.txt"), "no end");
	}
	let run = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", "ulimit -n 64 && check --full --fix"]),
	);
	assert_eq!(run.code, Some(0_i32), "{run:?}");
	for number in 0..FILE_COUNT {
		assert_eq!(project.read(&format!("{number}.txt")), "no end\n");
	}
}
