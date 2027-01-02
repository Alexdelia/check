use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::gate::{FORCE, FULL};
use crate::project::Project;

const BYTECODE: &str = "__pycache__/a.cpython-313.pyc";
const MUCH_LATER: Duration = Duration::from_secs(4_000_000_000);

fn change_time(path: &Path) -> Duration {
	let metadata = fs::metadata(path).unwrap();
	Duration::new(
		metadata.ctime().try_into().unwrap(),
		metadata.ctime_nsec().try_into().unwrap(),
	)
}

fn set_time(path: &Path, since_epoch: Duration) {
	File::options()
		.write(true)
		.open(path)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH.checked_add(since_epoch).unwrap())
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
fn type_cache_in_a_marked_folder_is_gone_before_the_run_too() {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\nmarker = \"app.toml\"\n");
	project.tool("tool", "[ -e a.py ] && [ ! -e .mypy_cache/cache.db ]");
	project.write(".gitignore", ".mypy_cache\n");
	project.write("one/app.toml", "");
	project.write("one/a.py", "1\n");
	project.write("one/.mypy_cache/cache.db", "old");
	let source = project.root().join("one/a.py");
	set_time(&source, Duration::from_secs(change_time(&source).as_secs()));
	set_time(
		&project.root().join("one/.mypy_cache/cache.db"),
		change_time(&source)
			.checked_sub(Duration::from_nanos(1))
			.unwrap(),
	);
	let run = project.check(&FORCE);
	assert_eq!(run.code, Some(0_i32), "{text}", text = run.error_text());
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
		set_time(&project.root().join("a.py"), MUCH_LATER);
		for _ in 1..=2_u8 {
			let shown = project.shown(&FULL);
			assert!(!shown.contains("not stored"), "{shown}");
		}
	}
	let known = project.line_count("tool.log");
	drop(project.shown(&FULL));
	assert_eq!(project.line_count("tool.log"), known);
}
