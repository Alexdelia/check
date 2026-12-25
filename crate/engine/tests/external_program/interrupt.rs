use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::{Started, is_alive};

const HANG: &str = "
echo $$ >\"$top/started\"
read -r answer <\"$top/gate\"
";

fn hanging_project(setting: &str, name: &str) -> Project {
	let project = Project::new(setting);
	project.tool(name, HANG);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project
}

fn tool_pid(project: &Project) -> String {
	fs::read_to_string(project.path("started")).unwrap()
}

#[test]
fn interrupted_repair_stops_its_tool_and_starts_no_check() {
	let project = hanging_project(
		"[check.a]\ncommand = [\"judge\"]\nfix = [\"mend\"]\nfile = [\"*.txt\"]\ninput = []\n",
		"mend",
	);
	project.tool("judge", "echo run >>\"$top/judge.log\"");
	project.write("a.txt", "a\n");
	let run = Started::new(&project, "run", &["run", "fix"]);
	let tool = tool_pid(&project);
	run.signal(&project, "-INT");
	let captured = run.end();

	assert_eq!(captured.code, Some(130_i32));
	assert!(!is_alive(&tool));
	assert_eq!(project.line_count("judge.log"), 0);
	assert_snapshot!("repair", project.masked(&captured));
}

#[test]
fn terminated_run_stops_its_tool_and_stores_nothing() {
	for signal in ["-HUP", "-TERM"] {
		let project = hanging_project(
			"[check.a]\ncommand = [\"hang\"]\ninput = [\"**\"]\n",
			"hang",
		);
		let run = Started::new(&project, "run", &["run", "full"]);
		let tool = tool_pid(&project);
		run.signal(&project, signal);
		let captured = run.end();

		assert!(!captured.passed(), "{signal}");
		assert!(!is_alive(&tool), "{signal}");
		assert_eq!(
			project.shown(&["run", "plan", "full"]),
			"a  new\nexit Some(0)\n"
		);
	}
}

#[test]
fn check_that_waits_for_a_slot_ends_with_the_run() {
	let project = hanging_project(
		"[check.a]\ncommand = [\"hang\"]\ninput = [\"**\"]\n\n[check.b]\ncommand = [\"hang\"]\ninput = [\"**\"]\n",
		"hang",
	);
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
	let tool = tool_pid(&project);
	run.signal(&project, "-INT");
	let captured = run.end();

	assert_eq!(captured.code, Some(130_i32));
	assert!(!is_alive(&tool));
	assert_snapshot!("slot", project.masked(&captured));
}
