use std::fs;

use capture::Captured;

use crate::project::Project;
use crate::started::{Started, wait_until};

const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\nmarker = \"app.toml\"\ninput = [\"**\"]\nexclude = [\"gen/\"]\nparser = \"gcc\"\nfinding_exit = [1]\n";
const TOLD: &str = "warning: a: 1 finding in files that 'exclude' takes away\n";
const TOOL: &str =
	"echo run >>\"$top/tool.log\"; cat app.toml; echo \"gen/a.txt:1: error: bad\"; exit 1";

fn project(body: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool("tool", body);
	project.write("app.toml", "");
	project.write("gen/a.txt", "bad\n");
	project.write("b.txt", "b\n");
	project
}

fn text(captured: &Captured) -> String {
	[&captured.stdout, &captured.stderr]
		.map(|byte_list| String::from_utf8_lossy(byte_list).into_owned())
		.concat()
}

#[test]
fn stored_pass_tells_the_excluded_findings_again() {
	let project = project(TOOL);
	for _ in 0_i32..3_i32 {
		let shown = project.shown(&["run", "full"]);
		assert!(shown.contains(TOLD), "{shown}");
		assert!(shown.contains("OK "), "{shown}");
	}
	assert_eq!(project.line_count("tool.log"), 1);
	project.tool("tool", "echo run >>\"$top/tool.log\"");
	for _ in 0_i32..2_i32 {
		let shown = project.shown(&["run", "full"]);
		assert!(!shown.contains(TOLD), "{shown}");
	}
}

#[test]
fn run_that_waited_for_another_tells_the_excluded_findings() {
	let gated = format!("echo $$ >\"$top/started\"; read -r answer <\"$top/gate\"; {TOOL}");
	let project = project(&gated);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let first = Started::new(&project, "first", &["run", "full"]);
	drop(fs::read_to_string(project.path("started")).unwrap());
	let second = Started::new(&project, "second", &["run", "full"]);
	wait_until(&|| second.has_flight(&project));
	fs::write(project.path("gate"), "go\n").unwrap();
	for started in [first, second] {
		let end = started.end();
		assert_eq!(end.code, Some(0_i32));
		assert!(text(&end).contains(TOLD), "{told}", told = text(&end));
	}
	assert_eq!(project.line_count("tool.log"), 1);
}
