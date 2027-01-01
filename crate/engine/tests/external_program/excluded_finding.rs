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
	wait_until(&|| second.is_waiting(&project));
	fs::write(project.path("gate"), "go\n").unwrap();
	for started in [first, second] {
		let end = started.end();
		assert_eq!(end.code, Some(0_i32));
		assert!(text(&end).contains(TOLD), "{told}", told = text(&end));
	}
	assert_eq!(project.line_count("tool.log"), 1);
}

#[test]
fn run_that_ended_early_does_not_lose_the_excluded_findings() {
	let tool = "
echo run >>\"$top/tool.log\"
cat app.toml
case $PWD in
*/one)
	echo \"gen/a.txt:1: error: bad\"
	exit 1
	;;
esac
if [ -e \"$top/broken\" ]; then exit 3; fi
if [ -e \"$top/gate\" ]; then
	echo $$ >\"$top/started\"
	read -r answer <\"$top/gate\"
fi
";
	for is_stopped in [false, true] {
		let project = Project::new(SETTING);
		project.tool("tool", tool);
		for (name, text) in [
			("one/app.toml", ""),
			("one/gen/a.txt", "bad\n"),
			("two/app.toml", ""),
		] {
			project.write(name, text);
		}
		let argument_list = ["run", "full", "--jobs", "1"];
		if is_stopped {
			drop(project.fifo("started"));
			drop(project.fifo("gate"));
			let started = Started::new(&project, "stopped", &argument_list);
			drop(fs::read_to_string(project.path("started")).unwrap());
			started.signal(&project, "-INT");
			assert!(!started.end().passed());
			fs::remove_file(project.path("gate")).unwrap();
		} else {
			fs::write(project.path("broken"), "").unwrap();
			assert_ne!(project.code(&argument_list), 0_i32);
			fs::remove_file(project.path("broken")).unwrap();
		}
		for _ in 0_i32..2_i32 {
			let shown = project.shown(&argument_list);
			assert!(shown.contains(TOLD), "{is_stopped} {shown}");
			assert!(shown.contains("OK "), "{is_stopped} {shown}");
			assert_eq!(project.line_count("tool.log"), 3, "{is_stopped} {shown}");
		}
	}
}
