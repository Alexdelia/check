use std::fs;

use crate::project::Project;

const GENERATED: &str = "[check.generate]\ncommand = [\"generate\"]\nmarker = \"check.toml\"\ninput = [\"source\"]\n\n[check.lint]\ncommand = [\"lint\"]\nfile = [\"*.py\"]\ninput = []\nparser = \"gcc\"\n";
const LINT: &str = "echo \"$@\" >>\"$top/lint.log\"\nfor name in \"$@\"; do if grep --quiet bad \"$name\"; then echo \"$name:1:1: error: it is bad\"; exit 1; fi; done";

fn judged_text(project: &Project) -> String {
	fs::read_to_string(project.path("lint.log")).unwrap_or_default()
}

#[test]
fn kept_check_judges_the_file_another_check_wrote() {
	let project = Project::new(GENERATED);
	project.write("source", "good\n");
	project.write("a.py", "good\n");
	project.tool(
		"generate",
		"[ -e source ] && grep --quiet bad source && echo bad >gen.py; exit 0",
	);
	project.tool("lint", LINT);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.write("source", "bad\n");
	fs::write(project.path("lint.log"), "").unwrap();

	let shown = project.shown(&["run", "full"]);
	assert!(shown.contains("gen.py:1:1"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	assert_eq!(judged_text(&project), "gen.py\n");
}

#[test]
fn kept_policy_judges_the_file_another_check_wrote() {
	let project = Project::new(
		"[check.generate]\ncommand = [\"generate\"]\nmarker = \"check.toml\"\ninput = [\"source\"]\n\n[check.trailing-space]\nfile = [\"*.py\"]\n",
	);
	project.write("source", "good\n");
	project.write("a.py", "good\n");
	project.tool(
		"generate",
		"grep --quiet bad source && echo 'bad  ' >gen.py; exit 0",
	);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.write("source", "bad\n");

	let shown = project.shown(&["run", "full"]);
	assert!(shown.contains("gen.py"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
}

#[test]
fn kept_check_waits_for_the_check_it_is_after() {
	let project = Project::new(
		"[check.codegen]\ncommand = [\"generate\"]\nmarker = \"check.toml\"\ninput = [\"source\"]\n\n[check.test]\ncommand = [\"test-tool\"]\nmarker = \"check.toml\"\ninput = [\"gen.rs\"]\nafter = [\"codegen\"]\n",
	);
	project.write(".gitignore", "gen.rs\n");
	project.write("source", "good\n");
	project.tool("generate", "cat source >gen.rs");
	project.tool(
		"test-tool",
		"echo run >>\"$top/test.log\"\n! grep --quiet bad gen.rs",
	);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.write("source", "bad\n");
	fs::write(project.path("test.log"), "").unwrap();

	let shown = project.shown(&["run", "full"]);
	assert!(shown.contains("KO test"), "{shown}");
	assert_eq!(project.line_count("test.log"), 1, "{shown}");
}

#[test]
fn kept_checks_start_nothing_when_nothing_ran() {
	let project = Project::new(GENERATED);
	project.write("source", "good\n");
	project.write("a.py", "good\n");
	project.tool("generate", "exit 0");
	project.tool("lint", LINT);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	let shown = project.shown(&["run", "full"]);

	assert!(shown.contains("CACHE 2"), "{shown}");
	assert_eq!(judged_text(&project), "a.py\n");
}
