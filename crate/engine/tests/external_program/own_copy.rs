use std::fs;

use crate::project::Project;

const COMMIT: [&str; 6] = ["run", "full", "--jobs", "4", "--commit", "HEAD"];
const SETTING: &str =
	"[check.a]\ncommand = [\"tool\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n";

fn judged_commit(project: &Project) -> String {
	project.write("a.txt", "dirty\n");
	project.shown(&COMMIT)
}

#[test]
fn copy_that_a_check_changed_is_filled_again_before_the_next_run() {
	let project = Project::new(
		"[check.innocent]\ncommand = [\"innocent\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n\n[check.spoiler]\ncommand = [\"spoiler\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
	);
	project.tool(
		"innocent",
		"if mkdir \"$top/first\"; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi; ! grep --quiet bad a.txt",
	);
	project.tool(
		"spoiler",
		"if mkdir \"$top/spoiled\"; then read -r _ <\"$top/started\"; echo bad >a.txt; echo go >\"$top/gate\"; else echo bad >a.txt; fi",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project.write("a.txt", "good\n");
	project.commit("good");
	let shown = judged_commit(&project);

	assert!(shown.contains("KO spoiler"), "{shown}");
	assert!(!shown.contains("KO innocent"), "{shown}");
}

#[test]
fn file_that_the_check_makes_in_its_copy_is_no_moved_input() {
	let project = Project::new(SETTING);
	project.tool("tool", "echo run >>\"$top/tool.log\"; date +%N >made.txt");
	project.write("a.txt", "a\n");
	project.commit("a");
	let shown = judged_commit(&project);

	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	assert_eq!(project.line_count("tool.log"), 1, "{shown}");
}

#[test]
fn file_with_converted_line_ends_that_the_check_touches_is_no_moved_input() {
	let project = Project::new(SETTING);
	project.tool("tool", "echo run >>\"$top/tool.log\"; touch a.txt");
	project.write(".gitattributes", "*.txt text eol=crlf\n");
	project.write("a.txt", "a\r\n");
	project.commit("converted");
	assert_eq!(project.blob("HEAD:a.txt"), "a\n");
	let shown = judged_commit(&project);

	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	assert_eq!(project.line_count("tool.log"), 1, "{shown}");
}

#[test]
fn edit_between_the_plan_and_the_start_is_judged_once() {
	let project = Project::new(
		"[check.a]\ncommand = [\"edit\"]\nmarker = \"check.toml\"\ninput = [\"a.txt\"]\n\n[check.b]\ncommand = [\"tool\"]\nmarker = \"check.toml\"\ninput = [\"b.txt\"]\nafter = [\"a\"]\n",
	);
	project.tool("edit", "echo bad >b.txt");
	project.tool(
		"tool",
		"echo run >>\"$top/tool.log\"; ! grep --quiet bad b.txt",
	);
	project.write("a.txt", "a\n");
	project.write("b.txt", "good\n");

	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.line_count("tool.log"), 1);
	assert_eq!(
		fs::read_to_string(project.root().join("b.txt")).unwrap(),
		"bad\n"
	);
}
