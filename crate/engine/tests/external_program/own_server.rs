use crate::gate::FULL;
use crate::project::Project;

const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\n";
const SOURCE: &str = include_str!("../fixture/own_server.c");
const TOOL: &str = "echo run >>\"$top/tool.log\"\nread -r _ <a.json\n./server";

#[test]
fn result_of_a_check_that_asks_its_own_server_is_stored() {
	let project = Project::new(SETTING);
	project.tool("tool", TOOL);
	project.write("server.c", SOURCE);
	project.write("a.json", "1\n");
	drop(project.run("cc", &["-o", "server", "server.c"]));
	project.commit("files");
	for (name, run_count) in [("other", 1_usize), ("unrelated", 1), ("a.json", 2)] {
		drop(project.shown(&FULL));
		project.write(name, "2\n");
		let shown = project.shown(&FULL);
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
		assert!(!shown.contains("network"), "{shown}");
		assert_eq!(project.line_count("tool.log"), run_count, "{name}");
	}
}
