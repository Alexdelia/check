use std::fs;

use crate::project::{Project, program_on_path};

#[test]
fn a_second_run_comes_from_the_store() {
	let project = Project::sample();
	let first = project.check(&["--full"]);
	assert_eq!(first.code, Some(0_i32), "{first:?}");
	assert!(first.output.contains("OK 3|0/3"), "{first:?}");
	let second = project.check(&["--full"]);
	assert_eq!(second.code, Some(0_i32), "{second:?}");
	assert!(second.output.contains("CACHE 3"), "{second:?}");
	let forced = project.check(&["--full", "--force"]);
	assert!(forced.output.contains("OK 3|0/3"), "{forced:?}");
}

#[test]
fn a_failure_is_shown_and_exits_1() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	let ended = project.check(&[]);
	assert_eq!(ended.code, Some(1_i32), "{ended:?}");
	assert!(ended.output.contains("KO"), "{ended:?}");
	assert!(ended.output.contains("1:forbidden"), "{ended:?}");
}

#[test]
fn a_repair_is_written_and_passes() {
	let project = Project::sample();
	project.write("data.txt", "fine");
	assert_eq!(project.check(&[]).code, Some(1_i32));
	let repaired = project.check(&["--fix"]);
	assert_eq!(repaired.code, Some(0_i32), "{repaired:?}");
	assert_eq!(project.read("data.txt"), "fine\n");
}

#[test]
fn a_plan_runs_nothing() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	let plan = project.check(&["--plan"]);
	assert_eq!(plan.code, Some(0_i32), "{plan:?}");
	assert!(plan.output.contains("word"), "{plan:?}");
	assert_eq!(project.check(&[]).code, Some(1_i32));
}

#[test]
fn a_check_is_chosen_or_left_out() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	assert_eq!(project.check(&["final-newline"]).code, Some(0_i32));
	assert_eq!(project.check(&["--skip", "word"]).code, Some(0_i32));
	assert_eq!(
		project.check(&["--skip", "word,final-newline"]).code,
		Some(0_i32)
	);
	assert_eq!(project.check(&["word"]).code, Some(1_i32));
	let mut command = project.command(&project.root());
	let by_variable = command.env("CHECK_SKIP", "word, final-newline").output();
	assert_eq!(by_variable.expect("not started").status.code(), Some(0_i32));
}

#[test]
fn the_index_and_a_commit_are_judged_apart_from_the_worktree() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	assert_eq!(project.check(&["--staged"]).code, Some(0_i32));
	assert_eq!(project.check(&["--commit", "HEAD"]).code, Some(0_i32));
	project.git(&["add", "data.txt"]);
	project.write("data.txt", "fine\n");
	assert_eq!(project.check(&["--staged"]).code, Some(1_i32));
	assert_eq!(project.check(&[]).code, Some(0_i32));
}

#[test]
fn a_file_is_named_from_the_folder_of_the_caller() {
	let project = Project::sample();
	project.write("sub/a.txt", "no newline");
	let mut command = project.command(&project.root().join("sub"));
	let ended = command
		.args(["--file", "a.txt"])
		.output()
		.expect("not started");
	assert_eq!(ended.status.code(), Some(1_i32));
	assert_eq!(project.check(&["--file", "other.txt"]).code, Some(0_i32));
}

#[test]
fn a_report_shows_the_last_run_again() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	assert_eq!(project.check(&[]).code, Some(1_i32));
	let report = project.check(&["report"]);
	assert!(report.output.contains("1:forbidden"), "{report:?}");
}

#[test]
fn a_report_of_a_run_that_was_killed_says_so_and_fails_like_its_document() {
	let project = Project::sample();
	let run = project.check(&["--json"]).document();
	let folder = run["run_dir"].as_str().expect("no folder");
	fs::remove_file(project.root().join(folder).join("report.json")).expect("no report");

	let document = project.check(&["report", "--json"]);
	let text = project.check(&["report"]);

	assert_eq!(document.code, Some(69_i32), "{document:?}");
	assert_eq!(text.code, Some(69_i32), "{text:?}");
	assert!(
		text.error.contains("it was stopped or still runs"),
		"{text:?}"
	);
}

#[test]
fn a_script_whose_interpreter_is_lost_names_it() {
	let project = Project::new(&[(
		"check.toml",
		"[check.lost]\ncommand = [\"./dx/lost\"]\ninput = [\"dx/**\"]\n",
	)]);
	project.write_script("dx/lost", "");
	let searched = format!(
		"#!{env} no-python3\n",
		env = program_on_path("env").display()
	);
	for (line, text_list) in [
		(
			"#!/lost/python3\n",
			[
				"its interpreter /lost/python3 is not there",
				"#!/usr/bin/env NAME",
			],
		),
		(
			&searched,
			[
				"its interpreter no-python3 is not on the PATH",
				"install no-python3",
			],
		),
	] {
		project.write("dx/lost", line);
		let run = project.check(&["--full"]);
		assert_eq!(run.code, Some(69_i32), "{run:?}");
		for text in text_list {
			assert!(run.output.contains(text), "{text}: {run:?}");
		}
	}
}
