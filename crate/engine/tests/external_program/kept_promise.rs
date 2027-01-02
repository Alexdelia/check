use crate::gate::FULL;
use crate::project::Project;

const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\ncache = true\n";

fn run_count(project: &Project) -> usize {
	drop(project.shown(&FULL));
	project.line_count("tool.log")
}

#[test]
fn promise_kept_without_a_trace_ends_when_the_run_can_be_traced() {
	let mut project = Project::new(SETTING);
	project.tool(
		"tool",
		"echo run >>\"$top/tool.log\"; test \"$(<data)\" = good",
	);
	project.write(".gitignore", "data\n");
	project.commit("files");
	project.write("data", "good");

	project.trace_each_run();
	assert_eq!(run_count(&project), 1);
	assert_eq!(run_count(&project), 1);

	project.trace_no_run();
	project.write("data", "bad");
	assert_ne!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("tool.log"), 2);
	project.write("data", "good");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(run_count(&project), 3);
}
