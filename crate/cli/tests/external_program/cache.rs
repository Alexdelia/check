use assert_cmd::Command;

use crate::project::{Project, ended};

const CLEANED_WHILE_HELD: &str =
	"mkdir -p \"$1\"; echo x >\"$1/file\"; flock \"$1/lock\" check cache clean";

#[test]
fn the_size_is_shown_and_cleaning_makes_the_next_run_work() {
	let project = Project::sample();
	assert_eq!(project.check(&["--full"]).code, Some(0_i32));
	let status = project.check(&["cache"]);
	assert_eq!(status.code, Some(0_i32), "{status:?}");
	assert!(status.output.contains("cache/verdict"), "{status:?}");
	assert_eq!(project.check(&["cache", "status"]).output, status.output);
	let clean = project.check(&["cache", "clean"]);
	assert_eq!(clean.code, Some(0_i32), "{clean:?}");
	assert!(clean.output.contains("removed"), "{clean:?}");
	let next = project.check(&["--full"]);
	assert!(next.output.contains("OK 3|0/3"), "{next:?}");
}

#[test]
fn a_recent_result_survives_an_age() {
	let project = Project::sample();
	assert_eq!(project.check(&["--full"]).code, Some(0_i32));
	assert_eq!(
		project
			.check(&["cache", "clean", "--older-than", "1d"])
			.code,
		Some(0_i32)
	);
	let next = project.check(&["--full"]);
	assert!(next.output.contains("CACHE 3"), "{next:?}");
}

#[test]
fn a_cache_that_does_not_exist_yet_is_empty() {
	let project = Project::sample();
	assert_eq!(project.check(&["cache"]).code, Some(0_i32));
	assert_eq!(project.check(&["cache", "clean"]).code, Some(0_i32));
}

#[test]
fn the_status_is_1_line_per_kind() {
	let project = Project::sample();
	for argument_list in [["--full"].as_slice(), &["--full", "--staged"]] {
		assert_eq!(project.check(argument_list).code, Some(0_i32));
	}
	let status = project.check(&["cache", "status"]);
	let shown = project.without_root(&status.output);
	let row_list: Vec<Vec<&str>> = shown
		.lines()
		.map(|row| row.split_whitespace().take(2).collect())
		.collect();
	let place_list: Vec<&str> = row_list.iter().map(|row| row[0]).collect();
	assert_eq!(place_list, ["/cache/verdict", "/root"], "{shown}");
	assert!(row_list.iter().all(|row| row[1].ends_with('B')), "{shown}");
}

#[test]
fn a_repository_is_shown_with_its_last_use() {
	let project = Project::sample();
	assert_eq!(project.check(&["audit", "word"]).code, Some(0_i32));
	let status = project.check(&["cache"]);
	assert!(status.output.contains("/cache/repository/"), "{status:?}");
	assert!(status.output.trim_end().ends_with("ago"), "{status:?}");
}

#[test]
fn what_a_run_uses_is_kept_and_named() {
	let project = Project::sample();
	let ended = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", CLEANED_WHILE_HELD, "held"])
			.arg(project.outside("cache/repository/one/temporary/run")),
	);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert!(
		ended.error.contains("kept, a running check uses"),
		"{ended:?}"
	);
	assert!(
		project
			.outside("cache/repository/one/temporary/run/file")
			.exists()
	);
}
