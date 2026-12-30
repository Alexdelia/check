use std::fs;

use crate::gate::{FULL, gated_project, when_changed};
use crate::project::Project;

const EACH: &str = "[check.a]\ncommand = [\"gated\", \"{file}\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";
const FORCE_IN_TURN: [&str; 5] = ["run", "full", "force", "--jobs", "1"];
const IN_TURN: [&str; 4] = ["run", "full", "--jobs", "1"];
const LINT: &str = "if grep --quiet bad \"$1\"; then echo \"$1:1:1: error: it is bad\"; exit 1; fi";

fn asked_count(project: &Project, name: &str) -> usize {
	fs::read_to_string(project.path("gated.log"))
		.unwrap()
		.lines()
		.filter(|line| line.ends_with(name))
		.count()
}

fn lint_project() -> Project {
	let project = gated_project(EACH, LINT);
	project.write("b.txt", "b\n");
	project.commit("two");
	assert_eq!(project.code(&FULL), 0_i32);
	project
}

#[test]
fn stored_file_that_turns_bad_while_another_moves_is_judged_too() {
	let project = lint_project();
	project.write("b.txt", "bad\n");
	let captured = when_changed(&project, &FULL, 1, &|_| {
		project.write("a.txt", "bad\n");
		project.write("b.txt", "good\n");
	});

	assert_eq!(captured.code, Some(1_i32), "{captured:?}");
	assert_eq!(asked_count(&project, "a.txt"), 2);
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(asked_count(&project, "a.txt"), 2);
}

#[test]
fn bad_file_that_gets_another_name_during_the_run_stays_bad() {
	let project = lint_project();
	project.write("b.txt", "bad\n");
	let captured = when_changed(&project, &FULL, 1, &|_| {
		fs::rename(project.root().join("b.txt"), project.root().join("c.txt")).unwrap();
	});

	assert_eq!(captured.code, Some(1_i32), "{captured:?}");
	assert!(project.masked(&captured).contains("c.txt:1:1"));
}

#[test]
fn forced_run_judges_again_only_what_moved() {
	let project = gated_project(EACH, LINT);
	project.write("b.txt", "b\n");
	project.commit("two");
	let captured = when_changed(&project, &FORCE_IN_TURN, 2, &|turn| {
		if turn == 1 {
			project.write("b.txt", "good\n");
		}
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(asked_count(&project, "a.txt"), 1);
	assert_eq!(asked_count(&project, "b.txt"), 2);
}

#[test]
fn forced_run_takes_no_answer_of_an_earlier_run_for_a_file_that_moved() {
	let project = lint_project();
	project.write("b.txt", "other\n");
	let known = asked_count(&project, "b.txt");
	let captured = when_changed(&project, &FORCE_IN_TURN, 2, &|turn| {
		if turn == 1 {
			project.write("b.txt", "b\n");
		}
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(asked_count(&project, "b.txt"), known.saturating_add(2));
}

#[test]
fn file_judged_bad_in_this_run_is_no_stored_result() {
	let project = lint_project();
	project.write("b.txt", "bad\n");
	project.write("a.txt", "new\n");
	let captured = when_changed(&project, &IN_TURN, 2, &|turn| {
		if turn == 1 {
			project.write("a.txt", "good\n");
		}
	});

	assert_eq!(captured.code, Some(1_i32), "{captured:?}");
	assert!(!project.masked(&captured).contains("stored result"));
	assert!(project.shown(&FULL).contains("stored result"));
}
