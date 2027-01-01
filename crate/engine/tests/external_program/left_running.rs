use crate::gate::FULL;
use crate::project::Project;

const TRACKER: &str = "from multiprocessing.resource_tracker import main;main(3)";

fn shown(input: &str, word: &str) -> String {
	let project = Project::new(&format!(
		"[check.a]\ncommand = [\"tool\"]\ninput = {input}\n"
	));
	project.tool(
		"tool",
		&format!(
			"bash -c 'read -r -t 9 line <>{hold}' -c '{word}' >/dev/null 2>&1 &",
			hold = project.fifo("hold").display()
		),
	);
	project.write("word.txt", "one\n");
	project.commit("files");
	project.shown(&FULL)
}

#[test]
fn helper_of_a_python_program_is_not_named() {
	for input in ["\"recorded\"", "[\"word.txt\"]"] {
		let passed = shown(input, TRACKER);
		assert!(!passed.contains("left running"), "{passed}");
		let named = shown(input, "daemon");
		assert!(named.contains("left running: bash (pid "), "{named}");
	}
}
