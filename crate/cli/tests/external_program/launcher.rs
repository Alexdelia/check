use std::fs;

use tempfile::TempDir;
use trace::{Access, Supervisor};

use crate::project::Project;

#[test]
fn command_is_watched_through_its_own_launcher() {
	let folder = TempDir::new().unwrap();
	let project = Project::sample();
	project.write("input", "good\n");
	let supervisor = Supervisor::open(folder.path()).unwrap();
	let supervised = supervisor.expect(false);
	let mut line: Vec<&str> = supervised
		.word_list()
		.iter()
		.map(|word| word.to_str().unwrap())
		.collect();
	line.extend(["bash", "-c", "cat input; exit 3"]);
	let ended = project.check(&line);
	assert_eq!((ended.code, ended.output.as_str()), (Some(3_i32), "good\n"));
	let trace = supervised.report().trace.unwrap();
	let input = fs::canonicalize(project.root().join("input")).unwrap();
	assert_eq!(trace.access_map.get(&input), Some(&Access::Read));
}

#[test]
fn command_runs_without_anybody_who_watches() {
	let project = Project::sample();
	for folder in ["", "/no/such/folder"] {
		let ended = project.check(&["launcher", folder, "7", "session", "bash", "-c", "echo a"]);
		assert_eq!((ended.code, ended.output.as_str()), (Some(0_i32), "a\n"));
	}
}

#[test]
fn command_that_cannot_start_is_told() {
	let ended = Project::sample().check(&["launcher", "", "7", "session", "no-such-program"]);
	assert_eq!(ended.code, Some(71_i32), "{ended:?}");
	assert!(
		ended.error.contains("cannot start the command"),
		"{ended:?}"
	);
}
