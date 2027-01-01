use std::fs;

use tempfile::TempDir;
use trace::{Access, Journal, KEPT_FILE_COUNT, Supervisor};

use crate::project::Project;

#[test]
fn command_is_watched_through_its_own_launcher() {
	let folder = TempDir::new().unwrap();
	let project = Project::sample();
	project.write("input", "good\n");
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT).unwrap();
	let journal = Journal::default();
	let supervised = supervisor.expect(&journal);
	let mut line = vec!["launcher"];
	for word in supervised.word_list() {
		line.extend(["--word", word.to_str().unwrap()]);
	}
	line.extend(["--", "bash", "-c", "cat input; exit 3"]);
	let ended = project.check(&line);
	assert_eq!((ended.code, ended.output.as_str()), (Some(3_i32), "good\n"));
	supervised.report().trace.unwrap();
	let input = fs::canonicalize(project.root().join("input")).unwrap();
	assert_eq!(
		journal.take_trace().access_map.get(&input),
		Some(&Access::Read)
	);
}

#[test]
fn command_runs_without_anybody_who_watches() {
	let project = Project::sample();
	for folder in ["", "/no/such/folder"] {
		let ended = project.check(&[
			"launcher", "--word", folder, "--word", "7", "--", "bash", "-c", "echo a",
		]);
		assert_eq!((ended.code, ended.output.as_str()), (Some(0_i32), "a\n"));
	}
}

#[test]
fn command_that_cannot_start_is_told() {
	let ended = Project::sample().check(&["launcher", "--", "no-such-program"]);
	assert_eq!(ended.code, Some(127_i32), "{ended:?}");
	assert!(ended.error.contains("no-such-program"), "{ended:?}");
}
