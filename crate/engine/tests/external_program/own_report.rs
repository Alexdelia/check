use crate::gate::FULL;
use crate::project::Project;

const GREEN: &str = "OK 1|0/1 TIME\nexit Some(0)\n";

fn project(setting: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool("tool", &format!("echo run >>\"$top/tool.log\"\n{body}"));
	for name in ["a.json", "b", "named"] {
		project.write(name, "1\n");
	}
	project.commit("files");
	project
}

fn run_count(project: &Project) -> usize {
	drop(project.shown(&FULL));
	project.line_count("tool.log")
}

#[test]
fn report_a_command_names_and_writes_is_no_input() {
	for setting in [
		"command = [\"tool\", \"--report=report.xml\"]\n",
		"command = [\"tool\"]\nenv = { REPORT = \"report.xml\" }\n",
	] {
		let project = project(
			&format!("[check.a]\n{setting}"),
			"read -r _ <a.json; echo \"$EPOCHREALTIME\" >report.xml",
		);
		assert_eq!(project.shown(&FULL), GREEN, "{setting}");
		assert_eq!(run_count(&project), 1, "{setting}");
		project.write("a.json", "2\n");
		assert_eq!(project.shown(&FULL), GREEN, "{setting}");
		assert_eq!(run_count(&project), 2, "{setting}");
	}
}

#[test]
fn file_a_command_names_counts_without_a_trace_too() {
	let mut project = project(
		"[check.a]\ncommand = [\"tool\", \"named\"]\ncache = true\ninput = [\"b\"]\n",
		"",
	);
	project.trace_each_run();
	assert_eq!(run_count(&project), 1);
	project.write("a.json", "2\n");
	assert_eq!(run_count(&project), 1);
	project.write("named", "2\n");
	assert_eq!(run_count(&project), 2);
}

#[test]
fn measurement_that_is_made_anew_is_no_input() {
	let measuring = "read -r _ <a.json; rm -f .coverage; echo \"$EPOCHREALTIME\" >.coverage";
	let project = project("[check.a]\ncommand = [\"tool\"]\n", measuring);
	project.write(".gitignore", ".coverage\n");
	for turn in 1..=2 {
		project.write("a.json", &format!("{turn}\n"));
		assert_eq!(project.shown(&FULL), GREEN, "{turn}");
		assert_eq!(run_count(&project), turn);
	}
}

#[test]
fn report_a_command_looks_at_before_it_writes_is_left_out_by_input() {
	let project = project(
		"[check.a]\ncommand = [\"tool\"]\ninput = [\"!report.xml\"]\n",
		"read -r _ <a.json; if [ -e report.xml ]; then :; fi; echo \"$EPOCHREALTIME\" >report.xml",
	);
	for turn in 1..=3 {
		project.write("a.json", &format!("{turn}\n"));
		assert_eq!(project.shown(&FULL), GREEN, "{turn}");
		assert_eq!(run_count(&project), turn);
	}
}
