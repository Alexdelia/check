use crate::gate::FULL;
use crate::project::Project;

const PLAN: [&str; 3] = ["run", "plan", "full"];
const VERBOSE: [&str; 3] = ["run", "full", "verbose"];
const WALK: &str = "#!/usr/bin/env bash\nset -e\nfor path in rule.toml README.md; do [ -e $path ]; done\nread -r word <rule.toml\n[ \"$word\" != bad ]\n";

fn project(input: &str) -> Project {
	let project = Project::new(&format!(
		"[check.a]\ncommand = [\"bash\", \"walk.sh\"]\n{input}"
	));
	for (name, text) in [
		("README.md", "a\n"),
		("rule.toml", "good\n"),
		("walk.sh", WALK),
	] {
		project.write(name, text);
	}
	project.commit("files");
	project
}

#[test]
fn only_the_named_files_count_and_the_command_itself() {
	let project = project("input = [\"!**\", \"rule.toml\"]\n");
	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	project.write("README.md", "b\n");
	let stored = project.shown(&FULL);
	assert!(stored.contains("CACHE 1"), "{stored}");
	project.write("rule.toml", "bad\n");
	assert_eq!(project.code(&FULL), 1_i32);
	project.write("rule.toml", "good\n");
	assert_eq!(project.code(&FULL), 0_i32);
	project.write("walk.sh", "exit 1\n");
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn way_out_is_told_in_the_plan_and_in_a_verbose_run_only() {
	let project = project("");
	assert_eq!(project.code(&FULL), 0_i32);
	project.write("README.md", "b\n");
	let way_out = "input = [\"!**\", \"rule.toml\"] counts only what it read";
	let planned = project.shown(&PLAN);
	assert!(
		planned.contains(&format!(
			"a README.md changed, only looked at\nhelp: {way_out}\n"
		)),
		"{planned}"
	);
	let verbose = project.shown(&VERBOSE);
	for wanted in ["README.md changed, only looked at", way_out] {
		assert!(verbose.contains(wanted), "{verbose}");
	}
	project.write("README.md", "c\n");
	let usual = project.shown(&FULL);
	assert!(!usual.contains("only"), "{usual}");
}
