use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::gate::{FORCE, FULL};
use crate::project::Project;

const BYTECODE: &str = "__pycache__/a.cpython-313.pyc";
const MUCH_LATER: Duration = Duration::from_secs(4_000_000_000);

fn edited_in_another_second(source: &Path) {
	let later = SystemTime::UNIX_EPOCH.checked_add(MUCH_LATER).unwrap();
	File::options()
		.write(true)
		.open(source)
		.unwrap()
		.set_modified(later)
		.unwrap();
}

#[test]
fn bytecode_made_in_the_second_of_an_edit_is_gone_before_the_run() {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	project.tool("tool", &format!("[ ! -e {BYTECODE} ]"));
	project.write(".gitignore", "__pycache__\n");
	project.write("a.py", "1\n");
	project.write(BYTECODE, "old");
	assert_eq!(project.code(&FORCE), 0_i32);
}

#[test]
fn bytecode_of_a_source_git_ignores_is_never_trusted_after_an_edit() {
	for setting in ["", "input = [\"b\"]\n"] {
		let project = Project::new(&format!("[check.a]\ncommand = [\"tool\"]\n{setting}"));
		let compiled = "code=$(<__pycache__/gen.cpython-313.pyc) || { mkdir -p __pycache__; code=$(<gen.py); echo \"$code\" >__pycache__/gen.cpython-313.pyc; }";
		project.tool(
			"tool",
			&format!("{{ [ -e gen.py ]; {compiled}; }} 2>/dev/null; [ \"$code\" = good ]"),
		);
		project.write(".gitignore", "__pycache__\ngen.py\n");
		project.write("gen.py", "good\n");
		assert_eq!(project.code(&FORCE), 0_i32, "{setting}");
		project.write("gen.py", "evil\n");
		assert_eq!(project.code(&FULL), 1_i32, "{setting}");
	}
}

#[test]
fn type_cache_with_a_name_of_its_own_is_state_of_a_tool() {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	project.tool(
		"tool",
		"echo run >>\"$top/tool.log\"; read -r _ <a.py; mkdir -p state/own/3.13; [ -e state/own/CACHEDIR.TAG ] || echo '# This file is a cache directory tag automatically created by mypy.' >state/own/CACHEDIR.TAG; for name in cache.db cache.db-shm; do if [ -e state/own/3.13/$name ]; then read -r _ <state/own/3.13/$name; fi; echo \"$EPOCHREALTIME\" >state/own/3.13/$name; done",
	);
	project.write(".gitignore", "state\n");
	for turn in 1..=2_u8 {
		project.write("a.py", &format!("{turn}\n"));
		edited_in_another_second(&project.root().join("a.py"));
		for _ in 1..=2_u8 {
			let shown = project.shown(&FULL);
			assert!(!shown.contains("not stored"), "{shown}");
		}
	}
	let known = project.line_count("tool.log");
	drop(project.shown(&FULL));
	assert_eq!(project.line_count("tool.log"), known);
}
