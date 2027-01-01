use std::fs;

use crate::project::Project;
use crate::started::Started;

const SETTING: &str = "[check.a]\ncommand = [\"tool\", \"../rule\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";

fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool(
		"tool",
		"echo run >>\"$top/run.log\"; test ! -e \"$top/red\" || { echo 'a.txt:1:1: error: one'; exit 1; }",
	);
	project.write("a.txt", "a\n");
	project.commit("text");
	project.git(&["branch", "--force", "main"]);
	project
}

fn run_count(project: &Project) -> usize {
	fs::read_to_string(project.path("run.log")).map_or(0, |text| text.lines().count())
}

#[test]
fn outside_file_that_is_gone_is_remembered_until_every_file_passed() {
	let project = project();
	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(run_count(&project), 0);
	let rule = project.path("rule");
	fs::write(&rule, "1").unwrap();
	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(run_count(&project), 1);

	fs::remove_file(&rule).unwrap();
	fs::write(project.path("red"), "").unwrap();
	for count in [2, 3] {
		assert_eq!(project.code(&["run", "--", "force"]), 1_i32);
		assert_eq!(run_count(&project), count);
	}
	fs::remove_file(project.path("red")).unwrap();
	assert_eq!(project.code(&["run", "--", "force"]), 0_i32);
	assert_eq!(run_count(&project), 4);
	assert_eq!(project.code(&["run", "--", "force"]), 0_i32);
	assert_eq!(run_count(&project), 4);
}

#[test]
fn outside_file_that_is_gone_ends_with_a_stored_pass_too() {
	let project = project();
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	let rule = project.path("rule");
	fs::write(&rule, "1").unwrap();
	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(run_count(&project), 2);

	fs::remove_file(&rule).unwrap();

	for status in ["passed", "skipped"] {
		let document = project.document(&["run", "json"]);
		assert_eq!(document["check"][0]["status"], status);
	}
	assert_eq!(run_count(&project), 2);
}

#[test]
fn outside_file_that_came_during_a_run_is_remembered_once_it_is_gone() {
	let project = project();
	project.tool(
		"tool",
		"echo run >>\"$top/run.log\"; if mkdir \"$top/first\" 2>/dev/null; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi; test ! -e \"$top/red\" || { echo 'a.txt:1:1: error: one'; exit 1; }",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let rule = project.path("rule");
	let run = Started::new(&project, "run", &["run", "full"]);
	drop(fs::read(project.path("started")).unwrap());
	fs::write(&rule, "1").unwrap();
	fs::write(project.path("gate"), "go\n").unwrap();
	assert_eq!(run.end().code, Some(0_i32));
	assert_eq!(run_count(&project), 2);

	fs::remove_file(&rule).unwrap();
	fs::write(project.path("red"), "").unwrap();

	assert_eq!(project.code(&["run", "--", "force"]), 1_i32);
	assert_eq!(run_count(&project), 3);
}
