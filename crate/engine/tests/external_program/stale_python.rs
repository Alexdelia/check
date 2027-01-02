use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::gate::FORCE;
use crate::project::Project;

const BYTECODE: &str = "__pycache__/a.cpython-313.pyc";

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
