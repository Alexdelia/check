use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::{Started, wait_until};
use crate::word::word_project;

#[test]
fn recorded_check_runs_again_only_for_a_file_it_read() {
	let project = Project::new("[check.a]\ncommand = [\"reader\"]\n");
	project.tool("reader", "echo run >>\"$top/reader.log\"; cat a.txt");
	project.write("a.txt", "a\n");
	project.write("b.txt", "b\n");
	assert_snapshot!("recorded", project.shown(&["run", "full"]));
	project.write("b.txt", "not read\n");
	assert_snapshot!("recorded_unread", project.shown(&["run", "full"]));
	assert_eq!(project.line_count("reader.log"), 1);
	project.write("a.txt", "read\n");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("reader.log"), 2);
}

#[test]
fn lane_lets_1_check_run_at_a_time_across_processes() {
	let project = Project::new(
		"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\nlane = \"port\"\n\n\
		[check.b]\ncommand = [\"free\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\nlane = \"port\"\n",
	);
	project.tool(
		"gated",
		"echo $$ >\"$top/started\"; read -r answer <\"$top/gate\"; echo a >>\"$top/order.log\"",
	);
	project.tool("free", "echo b >>\"$top/order.log\"");
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let first = Started::new(&project, "first", &["run", "full", "--name", "a"]);
	drop(fs::read_to_string(project.path("started")).unwrap());
	let second = Started::new(&project, "second", &["run", "full", "--name", "b"]);
	wait_until(&|| second.has_flight(&project));
	fs::write(project.path("gate"), "go\n").unwrap();

	assert_eq!(first.end().code, Some(0_i32));
	assert_eq!(second.end().code, Some(0_i32));
	assert_eq!(
		fs::read_to_string(project.path("order.log")).unwrap(),
		"a\nb\n"
	);
}

#[test]
fn finding_in_a_file_that_is_not_touched_is_counted_after_the_others() {
	let project = Project::new(
		"[check.a]\ncommand = [\"both\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\nparser = \"gcc\"\n",
	);
	project.tool(
		"both",
		"echo \"far.txt:1:1: error: old\"; echo \"near.txt:1:1: error: new\"; exit 1",
	);
	project.write("far.txt", "far\n");
	project.write("near.txt", "near\n");
	project.git(&["add", "--all"]);
	project.commit("far");
	project.git(&["branch", "--force", "main"]);
	project.write("near.txt", "changed\n");

	assert_snapshot!("untouched_finding", project.shown(&["run"]));
}

#[test]
fn verdict_of_the_worktree_answers_for_the_commit() {
	let project = word_project();
	project.write("a.txt", "good\n");
	assert_eq!(project.code(&["run"]), 0_i32);
	project.commit("good");

	assert_eq!(project.code(&["run", "--commit", "HEAD"]), 0_i32);
	assert_eq!(project.line_count("word.log"), 1);
}
