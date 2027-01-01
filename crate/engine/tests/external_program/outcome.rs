use std::fmt::Write as _;
use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::word::word_project;

const CHAIN: &str = "
[check.first]
command = [\"bad\"]
input = [\"**\"]

[check.second]
command = [\"good\"]
input = [\"**\"]
after = [\"first\"]

[check.third]
command = [\"good\"]
input = [\"**\"]
after = [\"second\"]

[check.fourth]
command = [\"good\"]
input = [\"**\"]
";

fn chain_project() -> Project {
	let project = Project::new(CHAIN);
	project.tool("bad", "echo it is bad; exit 1");
	project.tool("good", "echo run >>\"$top/good.log\"");
	project.write("a.txt", "a\n");
	project
}

#[test]
fn first_run_is_green_and_the_second_one_answers_from_the_store() {
	let project = word_project();
	project.write("a.txt", "good\n");

	assert_snapshot!("green", project.shown(&["run"]));
	assert_snapshot!("stored", project.shown(&["run"]));
	assert_eq!(project.line_count("word.log"), 1);
}

#[test]
fn finding_is_shown_with_its_log_and_a_stored_failure_names_the_way_out() {
	let project = word_project();
	project.write("a.txt", "good\nbad\n");

	assert_snapshot!("red", project.shown(&["run"]));
	assert_snapshot!("stored_failure", project.shown(&["run"]));
	assert_eq!(project.line_count("word.log"), 1);
	assert_eq!(project.code(&["run", "force"]), 1_i32);
	assert_eq!(project.line_count("word.log"), 2);
}

#[test]
fn log_holds_every_failure_the_answer_names() {
	let project = word_project();
	project.write("a.txt", "bad\n");
	project.write("b.txt", "good\n");
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	project.write("b.txt", "bad\n");

	let document = project.document(&["run", "json", "full"]);
	let log = fs::read_to_string(document["check"][0]["log"].as_str().unwrap()).unwrap();
	assert_eq!(project.line_count("word.log"), 3);
	for name in ["a.txt", "b.txt"] {
		assert!(
			log.contains(&format!("{name}:1:1: error: bad word")),
			"{log}"
		);
	}
}

#[test]
fn failure_stops_only_what_waits_for_it() {
	let project = chain_project();

	assert_snapshot!("after", project.shown(&["run", "full"]));
	assert_eq!(project.line_count("good.log"), 1);
}

#[test]
fn missing_program_ends_with_69() {
	let project = Project::new("[check.a]\ncommand = [\"absent-tool\"]\ninput = [\"**\"]\n");

	assert_snapshot!("missing_program", project.shown(&["run", "full"]));
}

#[test]
fn program_killed_by_a_signal_is_broken_and_never_stored() {
	let project = Project::new("[check.a]\ncommand = [\"killed\"]\ninput = [\"**\"]\n");
	project.tool(
		"killed",
		"echo run >>\"$top/killed.log\"; echo last words; kill -KILL $$",
	);

	assert_snapshot!("broken", project.shown(&["run", "full"]));
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.line_count("killed.log"), 2);
}

#[test]
fn nothing_touched_is_never_a_bare_green_line() {
	let project = word_project();

	assert_snapshot!("untouched", project.shown(&["run"]));
	project.write("note.md", "a\n");
	assert_snapshot!("no_check", project.shown(&["run"]));
}

#[test]
fn offline_run_names_what_it_left_out() {
	let project = Project::new(
		"[check.a]\ncommand = [\"good\"]\ninput = [\"**\"]\nnetwork = true\n\n[check.b]\ncommand = [\"good\"]\ninput = [\"**\"]\n",
	);
	project.tool("good", "true");

	assert_snapshot!("offline", project.shown(&["run", "full", "offline"]));
}

#[test]
fn full_run_that_skips_everything_is_not_told_to_be_full() {
	let project =
		Project::new("[check.a]\ncommand = [\"good\"]\ninput = [\"**\"]\nnetwork = true\n");

	assert_snapshot!("all_skipped", project.shown(&["run", "full", "offline"]));
}

#[test]
fn plan_says_what_would_run_and_starts_nothing() {
	let project = word_project();
	project.write("a.txt", "good\n");
	project.write("b.txt", "good\n");

	assert_snapshot!("plan", project.shown(&["run", "plan"]));
	assert_eq!(project.line_count("word.log"), 0);
	assert_eq!(
		project.document(&["run", "plan", "json"])["check"][0]["status"],
		"planned"
	);
}

#[test]
fn many_checks_share_1_slot() {
	let mut setting = String::new();
	for number in 0_i32..25_i32 {
		write!(
			setting,
			"[check.c{number}]\ncommand = [\"alone\", \"{number}\"]\ninput = [\"**\"]\n\n"
		)
		.unwrap();
	}
	let project = Project::new(&setting);
	project.tool(
		"alone",
		"mkdir \"$top/busy\" || exit 1; echo run >>\"$top/alone.log\"; rmdir \"$top/busy\"",
	);

	let shown = project.shown(&["run", "full", "--jobs", "1"]);

	assert_eq!(shown, "OK 25|0/25 TIME\nexit Some(0)\n");
	assert_eq!(project.line_count("alone.log"), 25);
}

#[test]
fn variable_left_out_is_named_when_a_failure_asks_for_it() {
	let mut project = Project::new("[check.a]\ncommand = [\"needs\"]\ninput = [\"**\"]\n");
	project.set("DATABASE_URL", "secret-value");
	project.tool("needs", "echo \"DATABASE_URL must be set\"; exit 1");

	assert_snapshot!("withheld", project.shown(&["run", "full"]));
}
